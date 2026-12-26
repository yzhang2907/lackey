//! Device service: one dedicated thread owns the vendor channel, heartbeat, gesture state machine,
//! injector and action runner.
//!
//! The command line's `lackey run` and the desktop app share this layer. The outside sends
//! commands, reads snapshots and receives events through [`Service`]; the device thread never
//! blocks on the UI, and the UI never touches the device directly.
//!
//! Life cycle: enumerate the receiver → open → host takes control `01 01 10 00 03` → heartbeat
//! every 0.8 s → event loop → on stop, release all keys and hand control back `01 01 10 00 00`. If
//! the receiver disappears, go back to enumerating, retrying every second.

#![forbid(unsafe_code)]

mod lighting;
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use lackey_hid::{HidApi, InputWatch, Transport};
use lackey_host::runner::KEYBOARD_OWNER;
use lackey_host::{
    ActionRunner, GestureRouter, Halo, HostAction, HostKeymap, KeyEntry, Launcher, LayerLighting,
    MacroKeys, Transition,
};
use lackey_i18n::tr;
use lackey_input::{Injector, KeyBridge, RecordingInjector};
use lackey_proto::frame::Plaintext;
use lackey_proto::settings::NoiseReductionSetting;
use lackey_proto::{settings, status, Battery, Control, KeyConfigReply, Lighting, VendorKeyEvent};
use lighting::{layer_backlight_allowed, LightingScheduler};

/// Heartbeat interval.
pub const HEARTBEAT_INTERVAL: Duration = Duration::from_millis(800);
/// How long without a heartbeat echo before the receiver counts as disconnected.
pub const ECHO_TIMEOUT: Duration = Duration::from_secs(5);
/// Retry interval when there is no receiver.
pub const RETRY_INTERVAL: Duration = Duration::from_secs(1);
/// Interval for rechecking the key unit's online state; key events and battery broadcasts also set
/// it to online immediately.
pub const ONLINE_RECHECK: Duration = Duration::from_secs(10);
/// Recheck interval while a key is held: if the key unit drops off, the release never arrives, so
/// this must be noticed quickly.
pub const ONLINE_RECHECK_HOLDING: Duration = Duration::from_secs(2);
/// How long a halo menu stays open without input before it closes automatically.
pub const HALO_TIMEOUT: Duration = Duration::from_secs(4);
/// Key owner number used when running a halo menu option.
pub const HALO_OWNER: u8 = 0xFE;
const PUMP_TIMEOUT: Duration = Duration::from_millis(20);
const REPLY_TIMEOUT: Duration = Duration::from_millis(1500);

/// Service configuration.
pub struct Config {
    /// Host keymap; `None` means generate it from the device's six-slot table at startup.
    pub keymap: Option<HostKeymap>,
    /// Only record, do not inject.
    pub dry_run: bool,
    /// Select the receiver by serial number.
    pub serial: Option<String>,
    /// How long the device may be idle before handing control back and stopping the heartbeat, so
    /// the firmware can enter standby on its own; `None` means never.
    pub idle_timeout: Option<Duration>,
    /// How long the halo wheel may go without input before it closes automatically.
    pub halo_timeout: Duration,
    /// An error from before startup (such as an unreadable keymap file); it goes into `last_error`
    /// as soon as the service starts, so the UI can see it.
    pub startup_error: Option<String>,
}

/// Status snapshot readable from outside.
#[derive(Debug, Clone, Default)]
pub struct Snapshot {
    /// The vendor channel is open.
    pub connected: bool,
    /// The key unit is online (the status byte in the receiver's answer); `None` when unknown.
    pub online: Option<bool>,
    /// Most recent battery reading (query or broadcast).
    pub battery: Option<Battery>,
    /// Current host keymap.
    pub keymap: Option<HostKeymap>,
    /// Number of heartbeats sent.
    pub heartbeats: u64,
    /// Number of heartbeat echoes received.
    pub echoes: u64,
    /// Number of key edges injected.
    pub injected: u64,
    /// Most recent error text.
    pub last_error: Option<String>,
    /// Paused for idling: control has been handed back, waiting for device activity.
    pub paused: bool,
    /// Standby state reported by the device (notice 0x0D).
    pub standby: Option<bool>,
    /// Key unit link (notice 0x0B).
    pub link: Option<bool>,
    /// MO layers currently held, bottom to top; empty means only the base layer.
    pub active_layers: Vec<u8>,
    /// Effective backlight for the current set of active layers; `None` = leave the lights alone.
    pub effective_lighting: Option<LayerLighting>,
}

/// Events pushed to the outside.
#[derive(Debug, Clone)]
pub enum Event {
    /// The receiver has been opened.
    Connected,
    /// The receiver is gone; retrying.
    Disconnected,
    /// Physical control event, with the seconds since the service started.
    Key(VendorKeyEvent, f64),
    /// Output of the gesture state machine.
    Transitions(Vec<Transition>),
    /// Battery update.
    Battery(Battery),
    /// Open a halo menu, with the initially selected item.
    HaloShow(Halo, usize),
    /// The selected item of the halo menu changed.
    HaloSelect(usize),
    /// The halo menu closed (confirmed, cancelled or timed out).
    HaloHide,
    /// Idle timeout; control has been handed back.
    Paused,
    /// Activity detected; control taken again.
    Resumed,
    /// Error (injection, action, device).
    Error(String),
    /// The service has stopped.
    Stopped,
    /// The set of active layers changed (bottom to top).
    Layers(Vec<u8>),
    /// A new host keymap is in place (saved by the user, or the device table read late once the key
    /// unit woke up); its content is in the snapshot.
    KeymapChanged,
}

/// Commands sent to the device thread.
pub enum Command {
    /// Replace the host keymap; releases all held keys first.
    SetKeymap(HostKeymap),
    /// Read the six-slot table.
    ReadKeys(Sender<Result<Vec<KeyConfigReply>, String>>),
    /// Write one slot and read it back.
    WriteKey(
        u8,
        Vec<lackey_proto::KeyEntry>,
        Sender<Result<KeyConfigReply, String>>,
    ),
    /// Query the battery.
    QueryBattery(Sender<Result<Battery, String>>),
    /// Read device information (versions, noise reduction, lights); read-only and safe.
    QueryInfo(Sender<DeviceInfo>),
    /// Write light parameters: pass the desired values; the service works out the minimal write
    /// sequence from the current read-back and confirms each write.
    SetLighting(Lighting, Sender<Result<Lighting, String>>),
    /// Change the idle timeout; `None` means never pause.
    SetIdleTimeout(Option<Duration>),
    /// Change the halo wheel's auto-close time.
    SetHaloTimeout(Duration),
    /// Read the power and microphone settings.
    QueryPower(Sender<PowerInfo>),
    /// Write the sleep delay (seconds, 0 means never), verified by reading back.
    SetSleepDelay(u32, Sender<Result<u32, String>>),
    /// Write the standby delay (seconds), verified by reading back.
    SetStandbyDelay(u32, Sender<Result<u32, String>>),
    /// Microphone switch, verified by reading back.
    SetMicEnabled(bool, Sender<Result<bool, String>>),
    /// Noise reduction level 0 / 1 (low and high use Studio's fixed values), verified by reading
    /// back.
    SetNoiseReduction(u8, Sender<Result<NoiseReductionSetting, String>>),
    /// Stop.
    Stop,
}

/// Power and microphone settings; items that could not be read are `None`.
#[derive(Debug, Clone, Default)]
pub struct PowerInfo {
    pub standby: Option<bool>,
    pub standby_delay: Option<u32>,
    pub sleep_delay: Option<u32>,
    pub mic_enabled: Option<bool>,
    pub noise_reduction: Option<NoiseReductionSetting>,
    pub errors: Vec<String>,
}

/// Read-only device information; items that could not be queried are `None`.
#[derive(Debug, Clone, Default)]
pub struct DeviceInfo {
    pub firmware: Option<String>,
    pub dongle_firmware: Option<String>,
    pub noise_reduction: Option<[u8; 4]>,
    pub lighting: Option<Lighting>,
    pub errors: Vec<String>,
}

/// Injector factory. May be called more than once: after a first failure (for example, macOS has
/// not granted the Accessibility permission yet) it is retried from time to time.
pub type InjectorFactory =
    Box<dyn FnMut() -> Result<Box<dyn Injector>, lackey_input::Error> + Send>;

/// Factories that build the injector and launcher; called on the device thread.
pub struct Backends {
    pub injector: InjectorFactory,
    pub launcher: Box<dyn FnOnce() -> Box<dyn Launcher> + Send>,
}

impl Backends {
    /// Default backends for the current platform.
    pub fn platform() -> Backends {
        Backends {
            injector: Box::new(lackey_input::open_default),
            launcher: Box::new(lackey_wm::open_default),
        }
    }
}

/// Retry after the injector failed to open: only tried when there are key events, with at least
/// [`InjectorRetry::INTERVAL`] between attempts.
struct InjectorRetry {
    factory: InjectorFactory,
    last_attempt: Instant,
    /// The text written to `last_error` when opening failed; after recovery only this one is
    /// cleared, without overwriting other errors that came later.
    error: String,
}

impl InjectorRetry {
    const INTERVAL: Duration = Duration::from_secs(2);

    /// Returns `None` if the interval since the last attempt has not passed; otherwise calls the
    /// factory again.
    fn attempt(&mut self, now: Instant) -> Option<Result<Box<dyn Injector>, lackey_input::Error>> {
        if now.duration_since(self.last_attempt) < Self::INTERVAL {
            return None;
        }
        self.last_attempt = now;
        Some((self.factory)())
    }
}

/// Snapshot at service startup: the keymap from the config, and any error from before startup.
fn initial_snapshot(config: &Config) -> Snapshot {
    Snapshot {
        keymap: config.keymap.clone(),
        last_error: config.startup_error.clone(),
        ..Snapshot::default()
    }
}

/// Time until the next online recheck. If the last query failed, keep the long interval: a timeout
/// blocks the device thread for [`REPLY_TIMEOUT`], which must not happen every 2 seconds.
fn online_recheck_interval(holding: bool, last_failed: bool) -> Duration {
    if holding && !last_failed {
        ONLINE_RECHECK_HOLDING
    } else {
        ONLINE_RECHECK
    }
}

/// The device keymap could not be read at startup and the factory mapping is used for now: read it
/// once the key unit is online, backing off on failure.
struct PendingKeymap {
    next_attempt: Instant,
    backoff: Duration,
    /// The error reported most recently; the same error is not reported again, and it is cleared by
    /// this text once the read succeeds or the user changes the keymap.
    error: String,
}

impl PendingKeymap {
    const MIN_BACKOFF: Duration = Duration::from_secs(2);
    const MAX_BACKOFF: Duration = Duration::from_secs(30);

    fn new(error: String, now: Instant) -> PendingKeymap {
        PendingKeymap {
            next_attempt: now,
            backoff: Self::MIN_BACKOFF,
            error,
        }
    }

    /// Reconnected: may read again right away.
    fn reset(&mut self, now: Instant) {
        self.next_attempt = now;
        self.backoff = Self::MIN_BACKOFF;
    }

    /// Still could not read it: schedule the next attempt; returns whether to report this error
    /// (only when it differs from the last one).
    fn failed(&mut self, error: &str, now: Instant) -> bool {
        self.next_attempt = now + self.backoff;
        self.backoff = (self.backoff * 2).min(Self::MAX_BACKOFF);
        let new = self.error != error;
        self.error = error.to_string();
        new
    }
}

/// A new keymap is installed: write it to the snapshot; a keymap file error from startup no longer
/// holds, so clear it if it is still showing.
fn keymap_installed(snapshot: &mut Snapshot, map: HostKeymap, startup_error: Option<&str>) {
    snapshot.keymap = Some(map);
    if let Some(text) = startup_error {
        clear_error_if(snapshot, text);
    }
}

/// Clear `last_error` only if it is still `text`; if another error came later, keep that one.
fn clear_error_if(snapshot: &mut Snapshot, text: &str) {
    if snapshot.last_error.as_deref() == Some(text) {
        snapshot.last_error = None;
    }
}

/// Handle to a running service.
pub struct Service {
    commands: Sender<Command>,
    snapshot: Arc<Mutex<Snapshot>>,
    thread: Option<JoinHandle<()>>,
}

impl Service {
    /// Start the device thread. `on_event` is called on the device thread and must return quickly.
    pub fn spawn(
        config: Config,
        backends: Backends,
        on_event: Box<dyn Fn(Event) + Send>,
    ) -> Service {
        let (tx, rx) = mpsc::channel();
        let snapshot = Arc::new(Mutex::new(initial_snapshot(&config)));
        let shared = snapshot.clone();
        let thread = std::thread::Builder::new()
            .name("lackey-device".into())
            .spawn(move || {
                let mut worker = Worker::new(config, backends, rx, shared, on_event);
                worker.run();
            })
            .expect("could not create the device thread");
        Service {
            commands: tx,
            snapshot,
            thread: Some(thread),
        }
    }

    /// A copy of the current snapshot.
    pub fn snapshot(&self) -> Snapshot {
        self.snapshot.lock().map(|s| s.clone()).unwrap_or_default()
    }

    /// Send a command; returns `false` if the thread has exited.
    pub fn send(&self, command: Command) -> bool {
        self.commands.send(command).is_ok()
    }

    /// Stop and wait for the thread to finish.
    pub fn stop(mut self) {
        let _ = self.commands.send(Command::Stop);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl Drop for Service {
    fn drop(&mut self) {
        let _ = self.commands.send(Command::Stop);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

struct MacroKeyBridge<'a> {
    bridge: &'a mut KeyBridge,
    injector: &'a mut dyn Injector,
}

impl MacroKeys for MacroKeyBridge<'_> {
    type Error = lackey_input::Error;
    fn press(&mut self, entries: &[KeyEntry]) -> Result<(), Self::Error> {
        self.bridge.press(self.injector, KEYBOARD_OWNER, entries)
    }
    fn release(&mut self) -> Result<(), Self::Error> {
        self.bridge.release(self.injector, KEYBOARD_OWNER)
    }
}

struct Worker {
    config: Config,
    backends: Option<Backends>,
    commands: Receiver<Command>,
    snapshot: Arc<Mutex<Snapshot>>,
    on_event: Box<dyn Fn(Event) + Send>,
    router: GestureRouter,
    bridge: KeyBridge,
    injector: Option<Box<dyn Injector>>,
    injector_retry: Option<InjectorRetry>,
    runner: Option<ActionRunner<Box<dyn Launcher>>>,
    start: Instant,
    stray: (Sender<Plaintext>, Receiver<Plaintext>),
    halo: Option<HaloState>,
    halo_swallowed: std::collections::BTreeSet<u8>,
    idle_timeout: Option<Duration>,
    halo_timeout: Duration,
    last_activity: Instant,
    paused: bool,
    lighting: LightingScheduler,
    /// A device keymap read is still owed; kept across reconnects, and void once the user sets a
    /// keymap.
    keymap_pending: Option<PendingKeymap>,
}

struct HaloState {
    halo: Halo,
    selected: usize,
    last_input: Instant,
}

enum Flow {
    Reconnect,
    Stop,
}

impl Worker {
    fn new(
        config: Config,
        backends: Backends,
        commands: Receiver<Command>,
        snapshot: Arc<Mutex<Snapshot>>,
        on_event: Box<dyn Fn(Event) + Send>,
    ) -> Worker {
        let idle_timeout = config.idle_timeout;
        let halo_timeout = config.halo_timeout;
        Worker {
            config,
            backends: Some(backends),
            commands,
            snapshot,
            on_event,
            router: GestureRouter::new(),
            bridge: KeyBridge::new(),
            injector: None,
            injector_retry: None,
            runner: None,
            start: Instant::now(),
            stray: mpsc::channel(),
            halo: None,
            halo_swallowed: std::collections::BTreeSet::new(),
            idle_timeout,
            halo_timeout,
            last_activity: Instant::now(),
            paused: false,
            lighting: LightingScheduler::new(),
            keymap_pending: None,
        }
    }

    fn now(&self) -> f64 {
        self.start.elapsed().as_secs_f64()
    }

    fn update(&self, f: impl FnOnce(&mut Snapshot)) {
        if let Ok(mut s) = self.snapshot.lock() {
            f(&mut s);
        }
    }

    /// If the injector failed to open earlier, try again (for example, the user has just granted
    /// the Accessibility permission); on success it replaces the recorder.
    fn retry_injector(&mut self) {
        let Some(retry) = self.injector_retry.as_mut() else {
            return;
        };
        // Interval not reached or still failing: keep using the recorder and try again at the next
        // key event.
        if let Some(Ok(injector)) = retry.attempt(Instant::now()) {
            // Keys "held" on the recorder were never really pressed: clear them together with the
            // gesture state; controls still held must be released before they can be used again.
            if self.bridge.is_holding() {
                self.release_all_input(true);
            }
            self.injector = Some(injector);
            if let Some(retry) = self.injector_retry.take() {
                self.update(|s| clear_error_if(s, &retry.error));
            }
        }
    }

    fn fail(&self, text: String) {
        self.update(|s| s.last_error = Some(text.clone()));
        (self.on_event)(Event::Error(text));
    }

    fn run(&mut self) {
        // The backends are created here; if the injector fails, use the recorder for now and report
        // the error rather than keeping the service from starting, and retry later when there are
        // key events.
        if let Some(mut backends) = self.backends.take() {
            self.injector = Some(if self.config.dry_run {
                Box::new(RecordingInjector::default())
            } else {
                match (backends.injector)() {
                    Ok(i) => i,
                    Err(e) => {
                        let error = tr!(
                            "输入注入不可用，改为只记录：{e}",
                            "Input injection unavailable; key events are only logged: {e}",
                            "入力を送れないため、記録のみ行います：{e}"
                        );
                        self.fail(error.clone());
                        self.injector_retry = Some(InjectorRetry {
                            factory: backends.injector,
                            last_attempt: Instant::now(),
                            error,
                        });
                        Box::new(RecordingInjector::default())
                    }
                }
            });
            self.runner = Some(ActionRunner::new((backends.launcher)()));
        }
        loop {
            let api = match HidApi::new() {
                Ok(api) => api,
                Err(e) => {
                    self.fail(tr!(
                        "HID 初始化失败：{e}",
                        "HID initialization failed: {e}",
                        "HID の初期化に失敗しました：{e}"
                    ));
                    if self.wait_or_stop(RETRY_INTERVAL) {
                        break;
                    }
                    continue;
                }
            };
            let id = lackey_hid::enumerate(&api).into_iter().find(|d| {
                self.config
                    .serial
                    .as_ref()
                    .is_none_or(|s| d.serial.as_deref() == Some(s))
            });
            let Some(id) = id else {
                if self.wait_or_stop(RETRY_INTERVAL) {
                    break;
                }
                continue;
            };
            let mut transport = match Transport::open(&api, &id) {
                Ok(t) => t,
                Err(e) => {
                    self.fail(tr!(
                        "打开接收器失败：{e}",
                        "Could not open the receiver: {e}",
                        "レシーバーを開けませんでした：{e}"
                    ));
                    if self.wait_or_stop(RETRY_INTERVAL) {
                        break;
                    }
                    continue;
                }
            };
            let sender = self.stray.0.clone();
            transport.set_sink(Some(Box::new(move |frame: &Plaintext| {
                let _ = sender.send(*frame);
            })));
            let watch = InputWatch::open(&api, &id).ok();
            match self.session(&mut transport, watch) {
                Flow::Stop => {
                    self.teardown(&mut transport);
                    break;
                }
                Flow::Reconnect => {
                    self.teardown(&mut transport);
                    self.update(|s| {
                        s.connected = false;
                        s.online = None;
                    });
                    (self.on_event)(Event::Disconnected);
                }
            }
        }
        (self.on_event)(Event::Stopped);
    }

    /// Commands are still handled while waiting; returns `true` if a stop command was received.
    fn wait_or_stop(&mut self, duration: Duration) -> bool {
        let deadline = Instant::now() + duration;
        loop {
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return false;
            }
            match self.commands.recv_timeout(remaining) {
                Ok(Command::Stop) => return true,
                Ok(Command::SetKeymap(map)) => self.set_user_keymap(map),
                Ok(Command::ReadKeys(reply)) => {
                    let _ = reply.send(Err(not_connected()));
                }
                Ok(Command::WriteKey(_, _, reply)) => {
                    let _ = reply.send(Err(not_connected()));
                }
                Ok(Command::QueryBattery(reply)) => {
                    let _ = reply.send(Err(not_connected()));
                }
                Ok(Command::QueryInfo(reply)) => {
                    let _ = reply.send(DeviceInfo {
                        errors: vec![not_connected()],
                        ..DeviceInfo::default()
                    });
                }
                Ok(Command::SetLighting(_, reply)) => {
                    let _ = reply.send(Err(not_connected()));
                }
                Ok(Command::SetIdleTimeout(timeout)) => self.idle_timeout = timeout,
                Ok(Command::SetHaloTimeout(t)) => self.halo_timeout = t,
                Ok(Command::QueryPower(reply)) => {
                    let _ = reply.send(PowerInfo {
                        errors: vec![not_connected()],
                        ..PowerInfo::default()
                    });
                }
                Ok(Command::SetSleepDelay(_, reply)) | Ok(Command::SetStandbyDelay(_, reply)) => {
                    let _ = reply.send(Err(not_connected()));
                }
                Ok(Command::SetMicEnabled(_, reply)) => {
                    let _ = reply.send(Err(not_connected()));
                }
                Ok(Command::SetNoiseReduction(_, reply)) => {
                    let _ = reply.send(Err(not_connected()));
                }
                Err(mpsc::RecvTimeoutError::Timeout) => return false,
                Err(mpsc::RecvTimeoutError::Disconnected) => return true,
            }
        }
    }

    fn set_keymap(&mut self, map: HostKeymap) {
        // configure does nothing when the keymap is identical, so cancel separately first; it
        // cannot be relied on to release the keys.
        self.release_all_input(true);
        let transitions = self.router.configure(Some(map.clone()));
        self.apply(transitions);
        let startup_error = self.config.startup_error.clone();
        self.update(|s| keymap_installed(s, map, startup_error.as_deref()));
        self.refresh_layers();
        (self.on_event)(Event::KeymapChanged);
    }

    /// A keymap given by the user: takes priority over the device table, which is no longer read
    /// late.
    fn set_user_keymap(&mut self, map: HostKeymap) {
        self.settle_pending_keymap();
        self.set_keymap(map);
    }

    /// The late read of the device keymap is no longer needed; clear its error if it is still
    /// showing.
    fn settle_pending_keymap(&mut self) {
        if let Some(pending) = self.keymap_pending.take() {
            self.update(|s| clear_error_if(s, &pending.error));
        }
    }

    /// Whether to do the late read of the device keymap: still owed, due, and the key unit is
    /// online.
    fn keymap_read_due(&self, now: Instant) -> bool {
        self.keymap_pending
            .as_ref()
            .is_some_and(|p| now >= p.next_attempt)
            && self.snapshot().online == Some(true)
    }

    /// Handle the result of one late read.
    fn late_keymap(&mut self, result: Result<HostKeymap, String>, now: Instant) {
        match result {
            Ok(map) => {
                self.settle_pending_keymap();
                self.set_keymap(map);
            }
            Err(e) => {
                let error = tr!(
                    "本体在线，但读不到键位，仍用出厂映射，稍后再试：{e}",
                    "The key unit is online but its keymap could not be read; still using the factory mapping and will try again: {e}",
                    "本体はオンラインですがキーマップを読み取れません。出荷時の割り当てのまま、後でもう一度試します：{e}"
                );
                let report = self
                    .keymap_pending
                    .as_mut()
                    .is_some_and(|p| p.failed(&error, now));
                if report {
                    self.fail(error);
                }
            }
        }
    }

    /// Refresh the set of active layers: snapshot, event, backlight scheduling.
    fn refresh_layers(&mut self) {
        let layers = self.router.active_layers();
        let snapshot = self.snapshot();
        let changed = snapshot.active_layers != layers;
        let desired = snapshot
            .keymap
            .as_ref()
            .and_then(|m| m.effective_lighting(&layers).copied());
        self.lighting.note(desired, Instant::now());
        self.update(|s| {
            s.active_layers = layers.clone();
            s.effective_lighting = desired;
        });
        if changed {
            (self.on_event)(Event::Layers(layers));
        }
    }

    fn session(&mut self, transport: &mut Transport, mut watch: Option<InputWatch>) -> Flow {
        // The key unit may be in standby, so failing to read the keymap is not a failure: take
        // control with the default table first and read it once the unit wakes up.
        if self.config.keymap.is_none() && self.snapshot().keymap.is_none() {
            match read_keymap(transport) {
                Ok(map) => self.set_keymap(map),
                Err(e) => {
                    let error = tr!(
                        "本体暂时没有回复键位（可能在待机），先用出厂映射：{e}",
                        "The key unit did not return its keymap (it may be asleep); using the factory mapping for now: {e}",
                        "本体からキーマップが返ってきません（スタンバイ中かもしれません）。ひとまず出荷時の割り当てを使います：{e}"
                    );
                    self.fail(error.clone());
                    self.set_keymap(HostKeymap::default_keymap());
                    self.keymap_pending = Some(PendingKeymap::new(error, Instant::now()));
                }
            }
        } else if let Some(map) = self.snapshot().keymap {
            let _ = self.router.configure(Some(map));
            if let Some(pending) = self.keymap_pending.as_mut() {
                pending.reset(Instant::now());
            }
        }
        if let Err(e) = transport
            .set_software_online(true)
            .and_then(|()| transport.heartbeat())
        {
            self.fail(tr!(
                "主机接管失败：{e}",
                "Could not take control of the device: {e}",
                "デバイスの制御を取得できませんでした：{e}"
            ));
            return Flow::Reconnect;
        }
        let mut last_heartbeat = Instant::now();
        let mut last_echo = Instant::now();
        self.update(|s| {
            s.connected = true;
            s.heartbeats += 1;
        });
        (self.on_event)(Event::Connected);
        // The state of the device's lights is unknown after a reconnect: forget the last write so
        // the Layer 0 backlight is written again.
        self.lighting.failed();
        self.refresh_layers();
        let mut online_check_failed = !self.check_online(transport);
        let mut last_online_check = Instant::now();
        self.last_activity = Instant::now();
        self.paused = false;
        loop {
            match self.commands.try_recv() {
                Ok(Command::Stop) => return Flow::Stop,
                Ok(Command::SetKeymap(map)) => self.set_user_keymap(map),
                Ok(Command::ReadKeys(reply)) => {
                    let _ = reply.send(read_keys(transport).map_err(|e| e.to_string()));
                    self.drain_stray();
                }
                Ok(Command::WriteKey(index, entries, reply)) => {
                    let _ = reply.send(
                        transport
                            .write_key(index, &entries, REPLY_TIMEOUT)
                            .map_err(|e| e.to_string()),
                    );
                    self.drain_stray();
                }
                Ok(Command::QueryBattery(reply)) => {
                    let result = transport
                        .query_battery(REPLY_TIMEOUT)
                        .map_err(|e| e.to_string());
                    if let Ok(b) = &result {
                        self.update(|s| s.battery = Some(*b));
                        (self.on_event)(Event::Battery(*b));
                    }
                    let _ = reply.send(result);
                    self.drain_stray();
                }
                Ok(Command::QueryInfo(reply)) => {
                    let _ = reply.send(query_info(transport));
                    self.drain_stray();
                }
                Ok(Command::SetLighting(desired, reply)) => {
                    let _ = reply.send(set_lighting(transport, &desired));
                    // The settings page changed the device record directly (including the master
                    // switch): invalidate the cache and recompute for the current layer at once, so
                    // that switching back to "working" restores the per-layer backlight immediately
                    // instead of at the next key press.
                    self.lighting.failed();
                    self.refresh_layers();
                    self.drain_stray();
                }
                Ok(Command::SetIdleTimeout(timeout)) => {
                    self.idle_timeout = timeout;
                    self.last_activity = Instant::now();
                }
                Ok(Command::SetHaloTimeout(t)) => self.halo_timeout = t,
                Ok(Command::QueryPower(reply)) => {
                    let _ = reply.send(query_power(transport));
                    self.drain_stray();
                }
                Ok(Command::SetSleepDelay(seconds, reply)) => {
                    let _ = reply.send(write_u32_setting(
                        transport,
                        settings::sleep_delay_write(seconds),
                        &settings::SLEEP_DELAY_REQUEST,
                        settings::is_sleep_delay_reply,
                        seconds,
                    ));
                    self.drain_stray();
                }
                Ok(Command::SetStandbyDelay(seconds, reply)) => {
                    let _ = reply.send(write_u32_setting(
                        transport,
                        settings::standby_delay_write(seconds),
                        &settings::STANDBY_DELAY_REQUEST,
                        settings::is_standby_delay_reply,
                        seconds,
                    ));
                    self.drain_stray();
                }
                Ok(Command::SetMicEnabled(enabled, reply)) => {
                    let _ = reply.send(write_bool_setting(
                        transport,
                        settings::mic_enable_write(enabled),
                        &settings::MIC_ENABLE_REQUEST,
                        settings::is_mic_enable_reply,
                        enabled,
                    ));
                    self.drain_stray();
                }
                Ok(Command::SetNoiseReduction(level, reply)) => {
                    let _ = reply.send(set_noise_reduction(transport, level));
                    self.drain_stray();
                }
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => return Flow::Stop,
            }
            if !self.paused && last_heartbeat.elapsed() >= HEARTBEAT_INTERVAL {
                if let Err(e) = transport.heartbeat() {
                    self.fail(tr!(
                        "心跳发送失败：{e}",
                        "Could not send the heartbeat: {e}",
                        "ハートビートを送れませんでした：{e}"
                    ));
                    return Flow::Reconnect;
                }
                last_heartbeat = Instant::now();
                self.update(|s| s.heartbeats += 1);
            }
            match transport.recv(PUMP_TIMEOUT) {
                Ok(Some(frame)) => {
                    if self.handle_frame(&frame) {
                        last_echo = Instant::now();
                    }
                }
                Ok(None) => {}
                Err(e) => {
                    if !e.to_string().contains("Interrupted") {
                        self.fail(tr!(
                            "读取接收器失败：{e}",
                            "Could not read from the receiver: {e}",
                            "レシーバーから読み取れませんでした：{e}"
                        ));
                        return Flow::Reconnect;
                    }
                }
            }
            let now = self.now();
            let layers_before = self.router.active_layers();
            let transitions = self.router.advance(now);
            // A long-press MO reaching its threshold and knob turning on an OSL coming to a stop
            // only change the active layers and produce no transitions, so apply does not refresh
            // them.
            let layers_changed = self.router.active_layers() != layers_before;
            self.apply(transitions);
            if layers_changed {
                self.refresh_layers();
            }
            self.pump_runner(now);
            if !self.paused {
                if let Some(desired) = self.lighting.due(Instant::now()) {
                    match write_layer_lighting(transport, &desired) {
                        Ok(()) => self.lighting.written(desired),
                        Err(e) => {
                            self.lighting.failed_now(Instant::now());
                            self.fail(tr!(
                                "背光写入失败：{e}",
                                "Could not write the backlight: {e}",
                                "バックライトを書き込めませんでした：{e}"
                            ));
                        }
                    }
                    self.drain_stray();
                }
            }
            if self
                .halo
                .as_ref()
                .is_some_and(|h| h.last_input.elapsed() > self.halo_timeout)
            {
                self.close_halo();
            }
            // The wireless link may not be back yet when the receiver has just been plugged in, and
            // the first query answers "offline"; recheck periodically.
            if last_online_check.elapsed()
                >= online_recheck_interval(self.bridge.is_holding(), online_check_failed)
            {
                online_check_failed = !self.check_online(transport);
                last_online_check = Instant::now();
            }
            // Read the device keymap late, once the key unit wakes up (only if it could not be read
            // at startup and the user gave no config).
            if self.keymap_read_due(Instant::now()) {
                let result = read_keymap(transport).map_err(|e| e.to_string());
                self.drain_stray();
                self.late_keymap(result, Instant::now());
            }
            if self.paused {
                // While paused, only listen passively on the standard HID interface; take control
                // again on device activity.
                let activity = watch
                    .as_mut()
                    .map_or(Ok(false), |w| w.saw_activity(Duration::ZERO));
                match activity {
                    Ok(true) => {
                        if let Err(e) = transport
                            .set_software_online(true)
                            .and_then(|()| transport.heartbeat())
                        {
                            self.fail(tr!(
                                "重新接管失败：{e}",
                                "Could not take control back: {e}",
                                "制御を取り戻せませんでした：{e}"
                            ));
                            return Flow::Reconnect;
                        }
                        last_heartbeat = Instant::now();
                        last_echo = Instant::now();
                        self.last_activity = Instant::now();
                        self.paused = false;
                        self.update(|s| {
                            s.paused = false;
                            s.heartbeats += 1;
                        });
                        (self.on_event)(Event::Resumed);
                    }
                    Ok(false) => {}
                    Err(e) => {
                        self.fail(tr!(
                            "监听设备活动失败：{e}",
                            "Could not watch for device activity: {e}",
                            "デバイスの操作を監視できませんでした：{e}"
                        ));
                        watch = None;
                    }
                }
                continue;
            }
            if let Some(timeout) = self.idle_timeout {
                if self.last_activity.elapsed() >= timeout
                    && !self.bridge.is_holding()
                    && watch.is_some()
                {
                    self.release_all_input(false);
                    if let Err(e) = transport.set_software_online(false) {
                        self.fail(tr!(
                            "交还控制失败：{e}",
                            "Could not hand control back: {e}",
                            "制御を返せませんでした：{e}"
                        ));
                    }
                    self.paused = true;
                    self.update(|s| s.paused = true);
                    (self.on_event)(Event::Paused);
                    continue;
                }
            }
            if last_echo.elapsed() > ECHO_TIMEOUT {
                self.fail(tr!(
                    "5 秒没有收到心跳回显，接收器可能已断开。",
                    "No heartbeat echo for 5 seconds; the receiver may be disconnected.",
                    "5 秒間ハートビートの応答がありません。レシーバーが外れた可能性があります。"
                ));
                return Flow::Reconnect;
            }
        }
    }

    fn snapshot(&self) -> Snapshot {
        self.snapshot.lock().map(|s| s.clone()).unwrap_or_default()
    }

    /// Query once whether the key unit is online; returns whether the query succeeded. Errors and
    /// timeouts are only reported, not treated as offline.
    fn check_online(&mut self, transport: &mut Transport) -> bool {
        let result = transport.query_online(REPLY_TIMEOUT);
        // Frames received while waiting for the reply all precede it, so handle them first:
        // otherwise a key pressed just now would be ordered after "offline" and its release would
        // be missed.
        self.drain_stray();
        match result {
            Ok(online) => {
                self.set_online(online);
                true
            }
            Err(e) => {
                self.fail(tr!(
                    "在线查询失败：{e}",
                    "Online status query failed: {e}",
                    "オンライン状態の確認に失敗しました：{e}"
                ));
                false
            }
        }
    }

    /// Record the answer to an online query. One "offline" is enough: it is a status byte the
    /// receiver answered explicitly, not a timeout. A false alarm merely releases held keys, while
    /// a miss leaves a key held down.
    fn set_online(&mut self, online: bool) {
        let before = self.snapshot().online;
        self.update(|s| s.online = Some(online));
        if online {
            if before != Some(true) {
                // The key unit has just come online: redo a backlight write that failed earlier.
                self.refresh_layers();
            }
        } else if before != Some(false) || self.bridge.is_holding() {
            // Do this only once, when the unit really drops off; if it is already recorded as
            // offline but keys are still held (for example, the last release failed), release them
            // too.
            self.release_all_input(false);
        }
    }

    fn drain_stray(&mut self) {
        while let Ok(frame) = self.stray.1.try_recv() {
            self.handle_frame(&frame);
        }
    }

    /// Handle one frame; returns whether it is a heartbeat echo.
    fn handle_frame(&mut self, frame: &Plaintext) -> bool {
        if frame[..5] == status::HEARTBEAT {
            self.update(|s| s.echoes += 1);
            return true;
        }
        if let Some(event) = VendorKeyEvent::decode(frame) {
            // A key event from the key unit means it is certainly online and not idle.
            self.last_activity = Instant::now();
            self.update(|s| s.online = Some(true));
            self.retry_injector();
            let now = self.now();
            (self.on_event)(Event::Key(event, now));
            if self.intercept_for_halo(event) {
                return false;
            }
            let transitions = self.router.receive(event, now);
            self.apply(transitions);
            // Layer switches (MO press / release, TG / TO / OSL) produce no transitions themselves,
            // but the set of active layers has changed: refresh once more here.
            self.refresh_layers();
            return false;
        }
        if let Some((kind, value)) = settings::parse_state_notice(frame) {
            match kind {
                settings::NOTICE_STANDBY => self.update(|s| s.standby = Some(value == 1)),
                _ => {
                    self.update(|s| s.link = Some(value == 1));
                    if value == 0 {
                        // The key unit is disconnected while the receiver is still there: the
                        // release events will not come.
                        self.release_all_input(false);
                    }
                }
            }
            return false;
        }
        if status::is_battery_notice(frame) {
            self.update(|s| s.online = Some(true));
            if let Ok(b) = status::parse_battery_notice(frame) {
                let merged = Battery {
                    charging: self.snapshot().battery.and_then(|old| old.charging),
                    ..b
                };
                self.update(|s| s.battery = Some(merged));
                (self.on_event)(Event::Battery(merged));
            }
        }
        false
    }

    /// An open halo menu takes over the knob and keys; returns `true` when the event was consumed
    /// and must not go on to the gesture router.
    fn intercept_for_halo(&mut self, event: VendorKeyEvent) -> bool {
        let index = event.control.index();
        if !event.pressed {
            // When a press was swallowed, swallow its release too; route other releases as usual to
            // keep the physical state consistent.
            return self.halo_swallowed.remove(&index);
        }
        let Some(state) = self.halo.as_mut() else {
            return false;
        };
        state.last_input = Instant::now();
        match event.control {
            Control::KnobRight | Control::KnobLeft => {
                let n = state.halo.options.len();
                state.selected = if event.control == Control::KnobRight {
                    (state.selected + 1) % n
                } else {
                    (state.selected + n - 1) % n
                };
                (self.on_event)(Event::HaloSelect(state.selected));
                true
            }
            Control::KnobPress => {
                self.halo_swallowed.insert(index);
                let action = state.halo.options[state.selected].action.clone();
                self.close_halo();
                self.execute_halo_action(action);
                true
            }
            Control::Key1 | Control::Key2 | Control::Key3 => {
                self.halo_swallowed.insert(index);
                self.close_halo();
                true
            }
        }
    }

    fn open_halo(&mut self, id: &str) {
        let Some(halo) = self
            .snapshot()
            .keymap
            .as_ref()
            .and_then(|m| m.halo(id).cloned())
        else {
            self.fail(tr!(
                "光环菜单「{id}」不存在",
                "Halo menu \"{id}\" does not exist",
                "ハローメニュー「{id}」が存在しません"
            ));
            return;
        };
        self.halo = Some(HaloState {
            halo: halo.clone(),
            selected: 0,
            last_input: Instant::now(),
        });
        (self.on_event)(Event::HaloShow(halo, 0));
    }

    fn close_halo(&mut self) {
        if self.halo.take().is_some() {
            (self.on_event)(Event::HaloHide);
        }
    }

    fn execute_halo_action(&mut self, action: HostAction) {
        match action {
            HostAction::Keyboard(entries) => {
                let Some(mut injector) = self.injector.take() else {
                    return;
                };
                let result = self
                    .bridge
                    .press(injector.as_mut(), HALO_OWNER, &entries)
                    .and_then(|()| self.bridge.release(injector.as_mut(), HALO_OWNER));
                self.injector = Some(injector);
                if let Err(e) = result {
                    self.fail(tr!(
                        "光环选项按键失败：{e}",
                        "Halo option: sending keys failed: {e}",
                        "ハローの選択肢：キーを送れませんでした：{e}"
                    ));
                }
            }
            HostAction::PointerMove(delta) => {
                if let Some(injector) = self.injector.as_mut() {
                    if let Err(e) = injector.pointer_move(delta.dx, delta.dy) {
                        self.fail(tr!(
                            "光环选项指针移动失败：{e}",
                            "Halo option: moving the pointer failed: {e}",
                            "ハローの選択肢：ポインターを動かせませんでした：{e}"
                        ));
                    }
                }
            }
            HostAction::Scroll(delta) => {
                if let Some(injector) = self.injector.as_mut() {
                    // Positive vertical is up in the injection interface, while positive dy is down
                    // in the config.
                    if let Err(e) = injector.wheel(-delta.dy, delta.dx) {
                        self.fail(tr!(
                            "光环选项滚动失败：{e}",
                            "Halo option: scrolling failed: {e}",
                            "ハローの選択肢：スクロールできませんでした：{e}"
                        ));
                    }
                }
            }
            HostAction::Halo(id) => self.open_halo(&id),
            other => {
                if let Some(runner) = self.runner.as_mut() {
                    if let Err(e) = runner.enqueue(HALO_OWNER, other) {
                        self.fail(tr!(
                            "光环选项无法排队：{e}",
                            "Halo option could not be queued: {e}",
                            "ハローの選択肢をキューに入れられませんでした：{e}"
                        ));
                    }
                }
            }
        }
    }

    fn apply(&mut self, transitions: Vec<Transition>) {
        if transitions.is_empty() {
            return;
        }
        (self.on_event)(Event::Transitions(transitions.clone()));
        self.refresh_layers();
        let Some(mut injector) = self.injector.take() else {
            return;
        };
        let applied = self.bridge.apply(injector.as_mut(), transitions);
        let injected = self.bridge.events;
        self.update(|s| s.injected = injected);
        let mut errors = Vec::new();
        let mut halos = Vec::new();
        for (index, action) in applied.execute {
            let name = Control::name_of(index);
            match action {
                HostAction::Halo(id) => halos.push(id),
                HostAction::PointerMove(delta) => {
                    if let Err(e) = injector.pointer_move(delta.dx, delta.dy) {
                        errors.push(tr!(
                            "{name}指针移动失败：{e}",
                            "{name}: moving the pointer failed: {e}",
                            "{name}：ポインターを動かせませんでした：{e}"
                        ));
                    }
                }
                HostAction::Scroll(delta) => {
                    // One knob notch injects N wheel notches at once instead of going through the
                    // burst queue, so fast turning does not build up a backlog.
                    if let Err(e) = injector.wheel(-delta.dy, delta.dx) {
                        errors.push(tr!(
                            "{name}滚动失败：{e}",
                            "{name}: scrolling failed: {e}",
                            "{name}：スクロールできませんでした：{e}"
                        ));
                    }
                }
                other => {
                    if let Some(runner) = self.runner.as_mut() {
                        if let Err(e) = runner.enqueue(index, other) {
                            errors.push(tr!(
                                "{name}的动作无法排队：{e}",
                                "{name}: the action could not be queued: {e}",
                                "{name}：動作をキューに入れられませんでした：{e}"
                            ));
                        }
                    }
                }
            }
        }
        self.injector = Some(injector);
        for (index, e) in applied.failures {
            let name = Control::name_of(index);
            errors.push(tr!(
                "{name}注入失败：{e}",
                "{name}: sending input failed: {e}",
                "{name}：入力を送れませんでした：{e}"
            ));
            self.router.cancel_index(index);
        }
        for text in errors {
            self.fail(text);
        }
        for id in halos {
            self.open_halo(&id);
        }
    }

    fn pump_runner(&mut self, now: f64) {
        let (Some(runner), Some(injector)) = (self.runner.as_mut(), self.injector.as_mut()) else {
            return;
        };
        let mut keys = MacroKeyBridge {
            bridge: &mut self.bridge,
            injector: injector.as_mut(),
        };
        if let Err(e) = runner.pump(now, &mut keys) {
            let text = tr!(
                "动作执行失败：{e}",
                "Action failed: {e}",
                "動作の実行に失敗しました：{e}"
            );
            self.update(|s| s.last_error = Some(text.clone()));
            (self.on_event)(Event::Error(text));
        }
    }

    /// Release and forget all input state: close the halo, cancel actions and gestures, release all
    /// held keys. For `quarantine` see [`GestureRouter::cancel`]: use `true` while the link is up,
    /// so controls still held must be released first; use `false` on disconnect or offline, when
    /// the release event may already be lost and waiting for it would swallow the next press.
    fn release_all_input(&mut self, quarantine: bool) {
        self.close_halo();
        // The release of a swallowed press may never arrive; keeping it would swallow the next real
        // release too, leaving the key held down.
        self.halo_swallowed.clear();
        if let Some(runner) = self.runner.as_mut() {
            runner.cancel();
        }
        let transitions = self.router.cancel(quarantine);
        self.apply(transitions);
        if let Some(injector) = self.injector.as_mut() {
            for (index, e) in self.bridge.release_all(injector.as_mut()) {
                let name = Control::name_of(index);
                self.fail(tr!(
                    "{name}松开失败：{e}",
                    "{name}: release failed: {e}",
                    "{name}：キーを離せませんでした：{e}"
                ));
            }
        }
        // Releasing an MO produces no transitions, so apply does not refresh the active layers.
        self.refresh_layers();
    }

    fn teardown(&mut self, transport: &mut Transport) {
        self.release_all_input(false);
        let _ = transport.set_software_online(false);
        self.paused = false;
        self.update(|s| {
            s.connected = false;
            s.paused = false;
        });
    }
}

fn read_keys(transport: &mut Transport) -> Result<Vec<KeyConfigReply>, lackey_hid::Error> {
    Control::ALL
        .iter()
        .map(|c| transport.read_key(c.index(), REPLY_TIMEOUT))
        .collect()
}

/// Read the device's six-slot table and generate a base host mapping.
pub fn read_keymap(transport: &mut Transport) -> Result<HostKeymap, Box<dyn std::error::Error>> {
    let replies = read_keys(transport)?;
    let bindings: Vec<(u8, Vec<KeyEntry>)> = replies
        .iter()
        .map(|r| {
            (
                r.index,
                r.entries
                    .iter()
                    .map(|e| KeyEntry {
                        kind: e.kind.byte(),
                        code: e.code,
                    })
                    .collect(),
            )
        })
        .collect();
    Ok(HostKeymap::from_device_bindings(&bindings)?)
}

fn query_info(transport: &mut Transport) -> DeviceInfo {
    let mut info = DeviceInfo::default();
    match transport.transact(&settings::DONGLE_VERSION_REQUEST, REPLY_TIMEOUT, |f| {
        settings::is_dongle_version_reply(f)
    }) {
        Ok(f) => match settings::parse_version(&f) {
            Ok(v) => info.dongle_firmware = Some(v.to_string()),
            Err(e) => info.errors.push(tr!(
                "接收器版本：{e}",
                "Receiver version: {e}",
                "レシーバーのバージョン：{e}"
            )),
        },
        Err(e) => info.errors.push(tr!(
            "接收器版本：{e}",
            "Receiver version: {e}",
            "レシーバーのバージョン：{e}"
        )),
    }
    match transport.transact(&settings::FIRMWARE_VERSION_REQUEST, REPLY_TIMEOUT, |f| {
        settings::is_firmware_version_reply(f)
    }) {
        Ok(f) => match settings::parse_version(&f) {
            Ok(v) => info.firmware = Some(v.to_string()),
            Err(e) => info.errors.push(tr!(
                "本体版本：{e}",
                "Key unit version: {e}",
                "本体のバージョン：{e}"
            )),
        },
        Err(e) => info.errors.push(tr!(
            "本体版本：{e}",
            "Key unit version: {e}",
            "本体のバージョン：{e}"
        )),
    }
    match transport.transact(&settings::NOISE_REDUCTION_REQUEST, REPLY_TIMEOUT, |f| {
        settings::is_noise_reduction_reply(f)
    }) {
        Ok(f) => match settings::parse_noise_reduction(&f) {
            Ok(n) => info.noise_reduction = Some(n.raw),
            Err(e) => info.errors.push(noise_reduction_error(e)),
        },
        Err(e) => info.errors.push(noise_reduction_error(e)),
    }
    match read_lighting(transport) {
        Ok(l) => info.lighting = Some(l),
        Err(e) => info
            .errors
            .push(tr!("灯光：{e}", "Lights: {e}", "ライト：{e}")),
    }
    info
}

fn read_lighting(transport: &mut Transport) -> Result<Lighting, String> {
    let frame = transport
        .transact(&settings::LIGHTING_REQUEST, REPLY_TIMEOUT, |f| {
            settings::is_lighting_reply(f)
        })
        .map_err(|e| e.to_string())?;
    settings::parse_lighting(&frame).map_err(|e| e.to_string())
}

/// Write a layer's backlight on top of the device's current values: change only the kind and
/// brightness of the four lights, waiting for an acknowledgement of each write (no read-back
/// verification, saving two round trips).
fn write_layer_lighting(transport: &mut Transport, desired: &LayerLighting) -> Result<(), String> {
    let current = read_lighting(transport)?;
    // The global mode is not "working": the user chose all off / all on in the settings page, so
    // the per-layer backlight gives way and writes nothing.
    if !layer_backlight_allowed(current.mode) {
        return Ok(());
    }
    let target = desired.device_lighting(&current);
    let mut writes = settings::lighting_writes(&target, &current).map_err(|e| e.to_string())?;
    // The firmware only (re)starts the lights written this time, and lights not written are
    // interrupted: for lights that are on, write the effect and work time again whether or not they
    // changed, so they all restart together.
    for (i, light) in target.lights.iter().enumerate() {
        if light.kind != 0 {
            writes.push(settings::lighting_write_frame(&target, 0x04, i as u8));
            writes.push(settings::lighting_write_frame(&target, 0x08, i as u8));
        }
    }
    if std::env::var_os("LACKEY_DEBUG").is_some() {
        eprintln!("[lackey] backlight: current {current:?}\n[lackey] backlight: target {target:?}\n[lackey] backlight: {} writes", writes.len());
    }
    for request in &writes {
        transport
            .transact(request, REPLY_TIMEOUT, |f| {
                settings::matches_lighting_write_reply(f, request)
            })
            .map_err(|e| {
                tr!(
                    "灯光写入未确认：{e}",
                    "Light write was not acknowledged: {e}",
                    "ライトの書き込みが確認されませんでした：{e}"
                )
            })?;
    }
    Ok(())
}

/// Read back the current values first, write only the fields that differ, wait for each
/// acknowledgement, and finally verify by reading back.
fn set_lighting(transport: &mut Transport, desired: &Lighting) -> Result<Lighting, String> {
    let current = read_lighting(transport)?;
    let writes = settings::lighting_writes(desired, &current).map_err(|e| e.to_string())?;
    for request in &writes {
        transport
            .transact(request, REPLY_TIMEOUT, |f| {
                settings::matches_lighting_write_reply(f, request)
            })
            .map_err(|e| {
                tr!(
                    "灯光写入未确认：{e}",
                    "Light write was not acknowledged: {e}",
                    "ライトの書き込みが確認されませんでした：{e}"
                )
            })?;
    }
    let after = read_lighting(transport)?;
    if &after != desired {
        return Err(tr!(
            "灯光写入后读回与期望不一致",
            "Lights read back differently from what was written",
            "ライトの読み戻しが書き込んだ値と一致しません"
        ));
    }
    Ok(after)
}

fn read_u32(
    transport: &mut Transport,
    request: &[u8],
    matches: fn(&[u8]) -> bool,
) -> Result<u32, String> {
    let frame = transport
        .transact(request, REPLY_TIMEOUT, |f| matches(f))
        .map_err(|e| e.to_string())?;
    settings::parse_u32_reply(&frame).map_err(|e| e.to_string())
}

fn read_bool(
    transport: &mut Transport,
    request: &[u8],
    matches: fn(&[u8]) -> bool,
) -> Result<bool, String> {
    let frame = transport
        .transact(request, REPLY_TIMEOUT, |f| matches(f))
        .map_err(|e| e.to_string())?;
    settings::parse_bool_reply(&frame).map_err(|e| e.to_string())
}

/// Read the power and microphone settings; each item fails independently.
fn query_power(transport: &mut Transport) -> PowerInfo {
    let mut info = PowerInfo::default();
    match read_bool(
        transport,
        &settings::STANDBY_STATE_REQUEST,
        settings::is_standby_state_reply,
    ) {
        Ok(v) => info.standby = Some(v),
        Err(e) => info.errors.push(tr!(
            "待机状态：{e}",
            "Standby state: {e}",
            "スタンバイ状態：{e}"
        )),
    }
    match read_u32(
        transport,
        &settings::STANDBY_DELAY_REQUEST,
        settings::is_standby_delay_reply,
    ) {
        Ok(v) => info.standby_delay = Some(v),
        Err(e) => info.errors.push(tr!(
            "待机时间：{e}",
            "Standby delay: {e}",
            "スタンバイまで：{e}"
        )),
    }
    match read_u32(
        transport,
        &settings::SLEEP_DELAY_REQUEST,
        settings::is_sleep_delay_reply,
    ) {
        Ok(v) => info.sleep_delay = Some(v),
        Err(e) => info.errors.push(tr!(
            "休眠延时：{e}",
            "Sleep delay: {e}",
            "スリープまで：{e}"
        )),
    }
    match read_bool(
        transport,
        &settings::MIC_ENABLE_REQUEST,
        settings::is_mic_enable_reply,
    ) {
        Ok(v) => info.mic_enabled = Some(v),
        Err(e) => info.errors.push(tr!(
            "麦克风开关：{e}",
            "Microphone switch: {e}",
            "マイクのオン/オフ：{e}"
        )),
    }
    match transport.transact(&settings::NOISE_REDUCTION_REQUEST, REPLY_TIMEOUT, |f| {
        settings::is_noise_reduction_reply(f)
    }) {
        Ok(f) => match settings::parse_noise_reduction_setting(&f) {
            Ok(v) => info.noise_reduction = Some(v),
            Err(e) => info.errors.push(noise_reduction_error(e)),
        },
        Err(e) => info.errors.push(noise_reduction_error(e)),
    }
    info
}

/// After writing, do not wait for an acknowledgement frame (format unknown); verify directly by
/// reading back.
fn write_u32_setting(
    transport: &mut Transport,
    request: [u8; 8],
    read_request: &[u8],
    matches: fn(&[u8]) -> bool,
    expected: u32,
) -> Result<u32, String> {
    transport.send(&request).map_err(|e| e.to_string())?;
    std::thread::sleep(Duration::from_millis(150));
    let actual = read_u32(transport, read_request, matches)?;
    if actual != expected {
        return Err(tr!(
            "写入后读回为 {actual}，期望 {expected}",
            "Read back {actual} after writing, expected {expected}",
            "書き込み後の読み戻しが {actual} でした（期待値 {expected}）"
        ));
    }
    Ok(actual)
}

fn write_bool_setting(
    transport: &mut Transport,
    request: [u8; 5],
    read_request: &[u8],
    matches: fn(&[u8]) -> bool,
    expected: bool,
) -> Result<bool, String> {
    transport.send(&request).map_err(|e| e.to_string())?;
    std::thread::sleep(Duration::from_millis(150));
    let actual = read_bool(transport, read_request, matches)?;
    if actual != expected {
        return Err(tr!(
            "写入后读回为 {actual}，期望 {expected}",
            "Read back {actual} after writing, expected {expected}",
            "書き込み後の読み戻しが {actual} でした（期待値 {expected}）"
        ));
    }
    Ok(actual)
}

fn set_noise_reduction(
    transport: &mut Transport,
    level: u8,
) -> Result<NoiseReductionSetting, String> {
    if level > 1 {
        return Err(tr!(
            "降噪等级只能是 0 或 1",
            "Noise reduction level must be 0 or 1",
            "ノイズ低減のレベルは 0 か 1 です"
        ));
    }
    let (low, high) = settings::NOISE_REDUCTION_STUDIO_PARAMS;
    transport
        .send(&settings::noise_reduction_write(level, low, high))
        .map_err(|e| e.to_string())?;
    std::thread::sleep(Duration::from_millis(150));
    let frame = transport
        .transact(&settings::NOISE_REDUCTION_REQUEST, REPLY_TIMEOUT, |f| {
            settings::is_noise_reduction_reply(f)
        })
        .map_err(|e| e.to_string())?;
    let actual = settings::parse_noise_reduction_setting(&frame).map_err(|e| e.to_string())?;
    if actual.level != level {
        return Err(tr!(
            "写入后读回等级为 {}，期望 {level}",
            "Read back level {} after writing, expected {level}",
            "書き込み後の読み戻しレベルが {} でした（期待値 {level}）",
            actual.level
        ));
    }
    Ok(actual)
}

/// Common reply to commands when no receiver is connected.
fn not_connected() -> String {
    tr!(
        "接收器未连接",
        "Receiver not connected",
        "レシーバーが接続されていません"
    )
}

/// Error written to the device information when the noise reduction setting cannot be read.
fn noise_reduction_error(e: impl std::fmt::Display) -> String {
    tr!("降噪：{e}", "Noise reduction: {e}", "ノイズ低減：{e}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn startup_error_is_shown_from_the_start() {
        let config = Config {
            keymap: None,
            dry_run: true,
            serial: None,
            idle_timeout: None,
            halo_timeout: HALO_TIMEOUT,
            startup_error: Some("keymap file unreadable".into()),
        };
        assert_eq!(
            initial_snapshot(&config).last_error.as_deref(),
            Some("keymap file unreadable")
        );
    }

    #[test]
    fn installing_a_keymap_clears_only_the_startup_error() {
        // After a successful save, "the keymap file could not be read at startup" no longer holds
        // and must be cleared; other errors that came later are kept.
        let mut s = Snapshot {
            last_error: Some("keymap file unreadable".into()),
            ..Snapshot::default()
        };
        keymap_installed(
            &mut s,
            HostKeymap::default_keymap(),
            Some("keymap file unreadable"),
        );
        assert_eq!(s.last_error, None);
        assert_eq!(s.keymap, Some(HostKeymap::default_keymap()));
        let mut s = Snapshot {
            last_error: Some("receiver disconnected".into()),
            ..Snapshot::default()
        };
        keymap_installed(
            &mut s,
            HostKeymap::default_keymap(),
            Some("keymap file unreadable"),
        );
        assert_eq!(s.last_error.as_deref(), Some("receiver disconnected"));
    }

    #[test]
    fn injector_recovery_keeps_a_newer_error() {
        let mut s = Snapshot {
            last_error: Some("injector".into()),
            ..Snapshot::default()
        };
        clear_error_if(&mut s, "injector");
        assert_eq!(s.last_error, None);
        s.last_error = Some("keymap read failed".into());
        clear_error_if(&mut s, "injector");
        assert_eq!(s.last_error.as_deref(), Some("keymap read failed"));
    }

    #[test]
    fn injector_retry_waits_for_the_interval_then_calls_the_factory() {
        let calls = Arc::new(AtomicUsize::new(0));
        let counter = calls.clone();
        let start = Instant::now();
        let mut retry = InjectorRetry {
            factory: Box::new(move || {
                // The first retry still fails, the second succeeds.
                if counter.fetch_add(1, Ordering::SeqCst) == 0 {
                    Err(lackey_input::Error::Unsupported("test"))
                } else {
                    Ok(Box::new(RecordingInjector::default()) as Box<dyn Injector>)
                }
            }),
            last_attempt: start,
            error: String::new(),
        };
        assert!(retry.attempt(start + Duration::from_millis(500)).is_none());
        assert_eq!(
            calls.load(Ordering::SeqCst),
            0,
            "the factory is not called within the interval"
        );
        assert!(matches!(
            retry.attempt(start + InjectorRetry::INTERVAL),
            Some(Err(_))
        ));
        assert!(retry
            .attempt(start + InjectorRetry::INTERVAL + Duration::from_secs(1))
            .is_none());
        assert!(matches!(
            retry.attempt(start + InjectorRetry::INTERVAL * 2),
            Some(Ok(_))
        ));
        assert_eq!(calls.load(Ordering::SeqCst), 2);
    }

    /// An injector that only records key edges; tests read the record from outside.
    struct SharedInjector(Arc<Mutex<Vec<(u8, bool)>>>);

    impl SharedInjector {
        fn log(&self, entries: &[KeyEntry], down: bool) {
            let mut keys = self.0.lock().unwrap();
            keys.extend(entries.iter().map(|e| (e.code, down)));
        }
    }

    impl Injector for SharedInjector {
        fn press(&mut self, entries: &[KeyEntry]) -> Result<(), lackey_input::Error> {
            self.log(entries, true);
            Ok(())
        }
        fn release(&mut self, entries: &[KeyEntry]) -> Result<(), lackey_input::Error> {
            self.log(entries, false);
            Ok(())
        }
        fn mouse_button(
            &mut self,
            _: lackey_input::MouseButton,
            _: bool,
        ) -> Result<(), lackey_input::Error> {
            Ok(())
        }
        fn wheel(&mut self, _: i32, _: i32) -> Result<(), lackey_input::Error> {
            Ok(())
        }
        fn pointer_move(&mut self, _: i32, _: i32) -> Result<(), lackey_input::Error> {
            Ok(())
        }
    }

    /// A Worker that touches no device and injects nothing real: injections and events are all
    /// recorded, and frames are fed directly to `handle_frame`.
    struct Rig {
        worker: Worker,
        keys: Arc<Mutex<Vec<(u8, bool)>>>,
        events: Arc<Mutex<Vec<Event>>>,
        commands: Sender<Command>,
    }

    impl Rig {
        fn new() -> Rig {
            let config = Config {
                keymap: None,
                dry_run: true,
                serial: None,
                idle_timeout: None,
                halo_timeout: HALO_TIMEOUT,
                startup_error: None,
            };
            let backends = Backends {
                injector: Box::new(|| Err(lackey_input::Error::Unsupported("test"))),
                launcher: Box::new(|| unreachable!("tests do not launch apps")),
            };
            let (commands, rx) = mpsc::channel();
            let snapshot = Arc::new(Mutex::new(initial_snapshot(&config)));
            let events = Arc::new(Mutex::new(Vec::new()));
            let sink = events.clone();
            let on_event = Box::new(move |e| sink.lock().unwrap().push(e));
            let mut worker = Worker::new(config, backends, rx, snapshot, on_event);
            let keys = Arc::new(Mutex::new(Vec::new()));
            worker.injector = Some(Box::new(SharedInjector(keys.clone())));
            worker.set_keymap(test_keymap());
            Rig {
                worker,
                keys,
                events,
                commands,
            }
        }

        fn frame(&mut self, bytes: &[u8]) {
            let mut frame: Plaintext = [0; 56];
            frame[..bytes.len()].copy_from_slice(bytes);
            self.worker.handle_frame(&frame);
        }

        fn key(&mut self, control: Control, pressed: bool) {
            self.frame(&[0x8B, 0x10, 0, u8::from(pressed), control.index()]);
        }

        /// Take the key edges recorded so far.
        fn take_keys(&self) -> Vec<(u8, bool)> {
            std::mem::take(&mut *self.keys.lock().unwrap())
        }
    }

    /// Key 2 holds Enter (0x28), key 3 opens a halo.
    fn test_keymap() -> HostKeymap {
        HostKeymap::from_json(
            r#"{
              "version": 6, "doublePressWindow": 0.3, "longPressThreshold": 0.5,
              "halos": [{ "id": "h", "name": "h", "options": [
                { "label": "a", "action": { "keyboard": { "_0": [{ "type": 2, "code": 4 }] } } },
                { "label": "b", "action": { "keyboard": { "_0": [{ "type": 2, "code": 5 }] } } }
              ] }],
              "controls": [
                { "index": 0, "press": [{ "type": 2, "code": 0 }] },
                { "index": 1, "press": [{ "type": 2, "code": 40 }], "pressBehavior": "hold" },
                { "index": 2, "press": [{ "type": 2, "code": 0 }], "pressAction": { "halo": { "_0": "h" } } },
                { "index": 3, "press": [{ "type": 2, "code": 0 }] },
                { "index": 4, "press": [{ "type": 2, "code": 0 }] },
                { "index": 5, "press": [{ "type": 2, "code": 0 }] }
              ]
            }"#
            .as_bytes(),
        )
        .unwrap()
    }

    #[test]
    fn a_swallowed_press_does_not_eat_a_release_after_reconnecting() {
        let mut rig = Rig::new();
        rig.key(Control::Key3, true);
        rig.key(Control::Key3, false);
        assert!(
            rig.worker.halo.is_some(),
            "{:?}",
            rig.events.lock().unwrap()
        );
        // The halo swallows key 2's press, and the connection drops before the release.
        rig.key(Control::Key2, true);
        assert!(rig.worker.halo_swallowed.contains(&Control::Key2.index()));
        rig.worker.release_all_input(false);
        assert!(rig.take_keys().is_empty());
        rig.key(Control::Key2, true);
        rig.key(Control::Key2, false);
        assert_eq!(rig.take_keys(), vec![(0x28, true), (0x28, false)]);
        assert!(!rig.worker.bridge.is_holding());
    }

    #[test]
    fn going_offline_releases_held_keys_once() {
        let mut rig = Rig::new();
        rig.worker.set_online(true);
        rig.key(Control::Key2, true);
        assert_eq!(rig.take_keys(), vec![(0x28, true)]);
        // Still online: leave held keys alone.
        rig.worker.set_online(true);
        assert!(rig.take_keys().is_empty());
        rig.worker.set_online(false);
        assert_eq!(rig.take_keys(), vec![(0x28, false)]);
        rig.events.lock().unwrap().clear();
        rig.worker.set_online(false);
        assert!(rig.take_keys().is_empty());
        assert!(rig.events.lock().unwrap().is_empty(), "not handled again");
        // The release event was lost; the first press after coming back online must work.
        rig.key(Control::Key2, true);
        assert_eq!(rig.take_keys(), vec![(0x28, true)]);
    }

    #[test]
    fn keys_held_while_already_marked_offline_are_released() {
        let mut rig = Rig::new();
        for before in [Some(false), None] {
            rig.key(Control::Key2, true);
            rig.worker.update(|s| s.online = before);
            rig.worker.set_online(false);
            assert_eq!(rig.take_keys(), vec![(0x28, true), (0x28, false)]);
        }
    }

    #[test]
    fn a_link_loss_notice_releases_keys_and_closes_the_halo() {
        let mut rig = Rig::new();
        rig.key(Control::Key2, true);
        rig.key(Control::Key3, true);
        assert!(rig.worker.halo.is_some());
        rig.take_keys();
        // A restored link and a standby notice do not release anything.
        rig.frame(&[0x0B, settings::NOTICE_LINK, 1]);
        rig.frame(&[0x0B, settings::NOTICE_STANDBY, 1]);
        assert!(rig.take_keys().is_empty());
        rig.frame(&[0x0B, settings::NOTICE_LINK, 0]);
        assert_eq!(rig.take_keys(), vec![(0x28, false)]);
        assert!(rig.worker.halo.is_none());
        let events = rig.events.lock().unwrap();
        assert!(events.iter().any(|e| matches!(e, Event::HaloHide)));
    }

    #[test]
    fn saving_the_same_keymap_still_releases_held_keys() {
        let mut rig = Rig::new();
        rig.key(Control::Key2, true);
        rig.worker.set_keymap(test_keymap());
        assert_eq!(rig.take_keys(), vec![(0x28, true), (0x28, false)]);
        // The gesture state is cleared too: the late release has no effect, and the next press
        // works normally.
        rig.key(Control::Key2, false);
        assert!(rig.take_keys().is_empty());
        rig.key(Control::Key2, true);
        assert_eq!(rig.take_keys(), vec![(0x28, true)]);
    }

    #[test]
    fn a_recovered_injector_starts_without_stale_holds() {
        let mut rig = Rig::new();
        rig.key(Control::Key2, true);
        rig.take_keys();
        let fresh = Arc::new(Mutex::new(Vec::new()));
        let keys = fresh.clone();
        rig.worker.injector_retry = Some(InjectorRetry {
            factory: Box::new(move || Ok(Box::new(SharedInjector(keys.clone())))),
            last_attempt: Instant::now() - InjectorRetry::INTERVAL,
            error: String::new(),
        });
        // Recovery happens during a release event: the old injector releases, and nothing is on the
        // new one.
        rig.key(Control::Key2, false);
        assert_eq!(rig.take_keys(), vec![(0x28, false)]);
        assert!(fresh.lock().unwrap().is_empty());
        rig.key(Control::Key2, true);
        assert_eq!(*fresh.lock().unwrap(), vec![(0x28, true)]);
    }

    #[test]
    fn online_is_rechecked_sooner_while_holding_unless_queries_fail() {
        assert_eq!(online_recheck_interval(false, false), ONLINE_RECHECK);
        assert_eq!(online_recheck_interval(true, false), ONLINE_RECHECK_HOLDING);
        assert_eq!(online_recheck_interval(true, true), ONLINE_RECHECK);
    }

    /// First start with the key unit asleep: factory mapping plus a pending late read.
    fn asleep_at_startup() -> (Rig, Instant) {
        let mut rig = Rig::new();
        let now = Instant::now();
        rig.worker.fail("standby".into());
        rig.worker.set_keymap(HostKeymap::default_keymap());
        rig.worker.keymap_pending = Some(PendingKeymap::new("standby".into(), now));
        rig.events.lock().unwrap().clear();
        (rig, now)
    }

    impl Rig {
        fn count(&self, matches: fn(&Event) -> bool) -> usize {
            let events = self.events.lock().unwrap();
            events.iter().filter(|e| matches(e)).count()
        }
    }

    #[test]
    fn the_device_keymap_is_read_once_the_unit_is_online() {
        let (mut rig, now) = asleep_at_startup();
        assert!(!rig.worker.keymap_read_due(now), "not online yet");
        rig.worker.set_online(true);
        assert!(rig.worker.keymap_read_due(now));
        rig.worker.late_keymap(Ok(test_keymap()), now);
        assert_eq!(rig.worker.snapshot().keymap, Some(test_keymap()));
        assert_eq!(rig.worker.snapshot().last_error, None);
        assert_eq!(rig.count(|e| matches!(e, Event::KeymapChanged)), 1);
        assert!(
            !rig.worker.keymap_read_due(now),
            "no more reads once it has been read"
        );
    }

    #[test]
    fn a_keymap_saved_while_disconnected_cancels_the_late_read() {
        let (mut rig, now) = asleep_at_startup();
        rig.commands
            .send(Command::SetKeymap(test_keymap()))
            .unwrap();
        assert!(!rig.worker.wait_or_stop(Duration::from_millis(5)));
        rig.worker.set_online(true);
        assert!(!rig.worker.keymap_read_due(now + PendingKeymap::MAX_BACKOFF));
        assert_eq!(rig.worker.snapshot().keymap, Some(test_keymap()));
        assert_eq!(rig.worker.snapshot().last_error, None);
    }

    #[test]
    fn failed_late_reads_back_off_and_report_each_error_once() {
        let (mut rig, mut now) = asleep_at_startup();
        rig.worker.set_online(true);
        for seconds in [2, 4, 8, 16, 30, 30] {
            assert!(rig.worker.keymap_read_due(now));
            rig.worker.late_keymap(Err("timeout".into()), now);
            let wait = Duration::from_secs(seconds);
            assert!(!rig
                .worker
                .keymap_read_due(now + wait - Duration::from_millis(1)));
            now += wait;
        }
        let is_error = |e: &Event| matches!(e, Event::Error(_));
        assert_eq!(
            rig.count(is_error),
            1,
            "the same error is reported only once"
        );
        assert!(rig
            .worker
            .snapshot()
            .last_error
            .unwrap()
            .contains("timeout"));
        rig.worker.late_keymap(Err("bad frame".into()), now);
        assert_eq!(rig.count(is_error), 2);
        assert_eq!(rig.count(|e| matches!(e, Event::KeymapChanged)), 0);
        // The error disappears once the read succeeds.
        rig.worker.late_keymap(Ok(test_keymap()), now);
        assert_eq!(rig.worker.snapshot().last_error, None);
    }

    #[test]
    fn a_toggled_hold_ends_when_the_link_drops_or_the_keymap_is_saved() {
        let mut map = test_keymap();
        map.controls[1].press_behavior = lackey_host::LongPressBehavior::Toggle;
        let endings: [fn(&mut Worker, HostKeymap); 3] = [
            |w, _| w.set_online(false),
            |w, _| w.release_all_input(false), // unplugging the receiver: teardown goes through here
            |w, map| w.set_user_keymap(map),   // saving an identical keymap counts too
        ];
        for end in endings {
            let mut rig = Rig::new();
            rig.worker.set_keymap(map.clone());
            rig.key(Control::Key2, true);
            rig.key(Control::Key2, false);
            assert_eq!(rig.take_keys(), vec![(0x28, true)]);
            end(&mut rig.worker, map.clone());
            assert_eq!(rig.take_keys(), vec![(0x28, false)]);
            // The lock is cleared too: the next press starts a new hold instead of ending one.
            rig.key(Control::Key2, true);
            assert_eq!(rig.take_keys(), vec![(0x28, true)]);
        }
    }
}
