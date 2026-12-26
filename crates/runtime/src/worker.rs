//! State and outer loop of the device thread: enumerate, open, run a session, reconnect.

mod halo;
mod input;
mod keymap;
mod session;
#[cfg(test)]
mod tests;

use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use lackey_hid::{HidApi, InputWatch, Transport};
use lackey_host::{ActionRunner, GestureRouter, Halo, Launcher};
use lackey_i18n::tr;
use lackey_input::{Injector, KeyBridge, RecordingInjector};
use lackey_proto::frame::Plaintext;

use crate::lighting::LightingScheduler;
use crate::retry::{InjectorRetry, PendingKeymap};
use crate::{Backends, Command, Config, DeviceInfo, Event, PowerInfo, Snapshot, RETRY_INTERVAL};

pub(crate) struct Worker {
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
    /// The last notch of the knob, while it still counts as turning.
    last_turn: Option<Instant>,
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
    pub(crate) fn new(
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
            last_turn: None,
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

    fn snapshot(&self) -> Snapshot {
        self.snapshot.lock().map(|s| s.clone()).unwrap_or_default()
    }

    fn fail(&self, text: String) {
        self.update(|s| s.last_error = Some(text.clone()));
        (self.on_event)(Event::Error(text));
    }

    pub(crate) fn run(&mut self) {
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
                            "Lackey 无法发送按键，设备暂时用不了：{e}",
                            "Lackey cannot send keys, so the device does nothing for now: {e}",
                            "Lackey からキーを送信できないため、現在デバイスは使えません：{e}"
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
                        "查找 USB 接收器时出错：{e}",
                        "Could not look for the receiver on USB: {e}",
                        "USB のレシーバーを検索できませんでした：{e}"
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
                        "连不上接收器：{e}",
                        "Could not open the receiver: {e}",
                        "レシーバーに接続できませんでした：{e}"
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

/// Common reply to commands when no receiver is connected.
fn not_connected() -> String {
    tr!(
        "接收器未连接",
        "Receiver not connected",
        "レシーバーが接続されていません"
    )
}
