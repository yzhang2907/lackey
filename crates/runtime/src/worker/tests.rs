//! Tests of the device thread, run without a device.

use std::sync::atomic::{AtomicUsize, Ordering};

use lackey_host::{HostKeymap, KeyEntry};
use lackey_proto::{Control, settings};

use super::session::online_recheck_interval;
use super::*;
use crate::snapshot::{clear_error_if, initial_snapshot, keymap_installed};
use crate::{HALO_TIMEOUT, ONLINE_RECHECK, ONLINE_RECHECK_HOLDING};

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
    assert!(
        retry
            .attempt(start + InjectorRetry::INTERVAL + Duration::from_secs(1))
            .is_none()
    );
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
        rig.worker
            .late_keymap(Err(lackey_hid::Error::Timeout.into()), now);
        let wait = Duration::from_secs(seconds);
        assert!(
            !rig.worker
                .keymap_read_due(now + wait - Duration::from_millis(1))
        );
        now += wait;
    }
    let is_error = |e: &Event| matches!(e, Event::Error(_));
    assert_eq!(
        rig.count(is_error),
        1,
        "the same error is reported only once"
    );
    assert!(
        rig.worker
            .snapshot()
            .last_error
            .unwrap()
            .contains("did not reply in time")
    );
    rig.worker
        .late_keymap(Err(lackey_proto::Error::InvalidFrame.into()), now);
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

#[test]
fn triggered_lights_follow_presses_and_toggle_holds() {
    use lackey_host::LightMode::{Off, Press, Solid, ToggleHold};
    let mut map = test_keymap();
    map.controls[1].press_behavior = lackey_host::LongPressBehavior::Toggle;
    map.lighting = Some(lackey_host::LayerLighting {
        lights: [Press, ToggleHold, Off, Press].map(|mode| lackey_host::LightEffect {
            mode,
            brightness: 20,
        }),
    });
    let mut rig = Rig::new();
    rig.worker.set_keymap(map);
    let modes = |rig: &Rig| {
        let lighting = rig.worker.snapshot().effective_lighting.unwrap();
        lighting.lights.map(|l| l.mode)
    };
    assert_eq!(modes(&rig), [Off; 4]);
    rig.key(Control::Key1, true);
    assert_eq!(modes(&rig), [Off; 4], "key 1 has no visible light");
    rig.key(Control::Key1, false);
    rig.key(Control::KnobPress, true);
    assert_eq!(modes(&rig), [Off, Off, Off, Solid]);
    rig.key(Control::KnobPress, false);
    assert_eq!(modes(&rig), [Off; 4]);
    rig.key(Control::Key2, true);
    rig.key(Control::Key2, false);
    assert_eq!(modes(&rig), [Off, Solid, Off, Off]);
    rig.key(Control::Key2, true);
    assert_eq!(modes(&rig), [Off; 4]);
}

#[test]
fn a_light_triggered_by_turning_stays_on_until_the_knob_stops() {
    use crate::lighting::TURN_LINGER;
    use lackey_host::LightMode::{Off, Solid, Turn};
    let mut map = test_keymap();
    map.lighting = Some(lackey_host::LayerLighting {
        lights: [Off, Off, Off, Turn].map(|mode| lackey_host::LightEffect {
            mode,
            brightness: 20,
        }),
    });
    let mut rig = Rig::new();
    rig.worker.set_keymap(map);
    let knob = |rig: &Rig| rig.worker.snapshot().effective_lighting.unwrap().lights[3].mode;
    assert_eq!(knob(&rig), Off);
    rig.key(Control::KnobRight, true);
    rig.key(Control::KnobRight, false);
    assert_eq!(
        knob(&rig),
        Solid,
        "the end of a notch is not the end of turning"
    );
    let first = rig.worker.last_turn.unwrap();
    rig.worker.note_turn(first + TURN_LINGER / 2);
    rig.worker.expire_turn(first + TURN_LINGER);
    assert_eq!(knob(&rig), Solid, "every notch extends it");
    rig.worker.expire_turn(first + TURN_LINGER * 2);
    assert_eq!(knob(&rig), Off);
}

#[test]
fn commands_without_a_receiver_are_answered_with_not_connected() {
    let mut rig = Rig::new();
    let (keys, keys_reply) = mpsc::channel();
    let (level, level_reply) = mpsc::channel();
    rig.commands.send(Command::ReadKeys(keys)).unwrap();
    rig.commands
        .send(Command::SetNoiseReduction(
            lackey_proto::NoiseReductionLevel::On,
            level,
        ))
        .unwrap();
    assert!(!rig.worker.wait_or_stop(Duration::from_millis(5)));
    assert!(matches!(
        keys_reply.try_recv(),
        Ok(Err(Error::NotConnected))
    ));
    assert!(matches!(
        level_reply.try_recv(),
        Ok(Err(Error::NotConnected))
    ));
}
