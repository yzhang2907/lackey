//! Scheduling of per-layer backlight writes: 100 ms debounce, writing to the device only when the
//! effective backlight changes.
use std::time::{Duration, Instant};

use lackey_host::LayerLighting;

// Wired up in the device thread (see refresh_layers in worker/keymap.rs and the connection loop in
// worker/session.rs).
pub(crate) const DEBOUNCE: Duration = Duration::from_millis(100);
/// How long after its last notch the knob still counts as turning. A notch is only a pulse, and a
/// whole run of turning takes one write to light up and one to go dark.
pub(crate) const TURN_LINGER: Duration = Duration::from_millis(300);
/// After a failed write, wait at least this long before trying the same value again (does not apply
/// when the layer really changed).
pub(crate) const RETRY_BACKOFF: Duration = Duration::from_secs(10);

/// The device's global light mode is the master switch: the per-layer backlight is written only in
/// "working" (2); "all off" (0) / "all on" (1) is the user's choice, and the runtime does
/// not override it.
pub(crate) fn layer_backlight_allowed(global_mode: u8) -> bool {
    global_mode == 2
}

/// Turns "active layers changed" into "what to write, and when".
pub(crate) struct LightingScheduler {
    /// The effective backlight there should be now; `None` = leave the lights alone.
    desired: Option<LayerLighting>,
    /// When `note` last changed the value; the debounce counts from here.
    changed_at: Option<Instant>,
    /// The value last written successfully; cleared after a failure.
    last_written: Option<LayerLighting>,
    /// When the last failure happened; retrying the same value waits for the backoff to pass.
    failed_at: Option<Instant>,
}

impl LightingScheduler {
    pub(crate) fn new() -> Self {
        LightingScheduler {
            desired: None,
            changed_at: None,
            last_written: None,
            failed_at: None,
        }
    }

    /// Record "what it should be now". A changed value restarts the debounce; so does an unchanged
    /// value that has not been written successfully yet (for example, the last write failed) once
    /// the backoff has passed, so retries after a failure follow later key presses without every
    /// press running into a timeout.
    pub(crate) fn note(&mut self, desired: Option<LayerLighting>, now: Instant) {
        if desired != self.desired {
            self.desired = desired;
            self.changed_at = Some(now);
        } else if desired.is_some()
            && desired != self.last_written
            && self.changed_at.is_none()
            && self
                .failed_at
                .is_none_or(|t| now.duration_since(t) >= RETRY_BACKOFF)
        {
            self.changed_at = Some(now);
        }
    }

    pub(crate) fn due(&mut self, now: Instant) -> Option<LayerLighting> {
        let changed_at = self.changed_at?;
        if now.duration_since(changed_at) < DEBOUNCE {
            return None;
        }
        self.changed_at = None;
        let desired = self.desired?;
        if Some(desired) == self.last_written {
            return None;
        }
        Some(desired)
    }

    pub(crate) fn written(&mut self, value: LayerLighting) {
        self.last_written = Some(value);
        self.failed_at = None;
    }

    /// A write failed, or the device record was changed elsewhere (the Lights page writes the mode
    /// directly): forget the cache and write again on the next layer change.
    pub(crate) fn failed(&mut self) {
        self.last_written = None;
    }

    /// Record the time of a failure, starting the backoff for retrying the same value.
    pub(crate) fn failed_now(&mut self, now: Instant) {
        self.failed();
        self.failed_at = Some(now);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lackey_host::{LightEffect, LightMode};

    fn l(b: u8) -> LayerLighting {
        LayerLighting {
            lights: [LightEffect {
                mode: LightMode::Solid,
                brightness: b,
            }; 4],
        }
    }

    #[test]
    fn layer_backlight_only_applies_in_work_mode() {
        assert!(layer_backlight_allowed(2));
        assert!(!layer_backlight_allowed(0));
        assert!(!layer_backlight_allowed(1));
    }

    #[test]
    fn nothing_is_written_without_a_record() {
        let t0 = Instant::now();
        let mut s = LightingScheduler::new();
        s.note(None, t0);
        assert_eq!(s.due(t0 + Duration::from_secs(1)), None);
    }

    #[test]
    fn writes_once_after_debounce_and_not_again_for_the_same_value() {
        let t0 = Instant::now();
        let mut s = LightingScheduler::new();
        s.note(Some(l(5)), t0);
        assert_eq!(
            s.due(t0 + Duration::from_millis(50)),
            None,
            "debounce not over yet"
        );
        assert_eq!(s.due(t0 + DEBOUNCE), Some(l(5)));
        s.written(l(5));
        s.note(Some(l(5)), t0 + Duration::from_millis(300));
        assert_eq!(
            s.due(t0 + Duration::from_millis(500)),
            None,
            "an unchanged value is not written again"
        );
    }

    #[test]
    fn press_and_quick_release_collapse_into_one_write() {
        let t0 = Instant::now();
        let mut s = LightingScheduler::new();
        s.note(Some(l(1)), t0);
        s.written(l(1));
        s.note(Some(l(2)), t0 + Duration::from_millis(10)); // MO pressed
        s.note(Some(l(1)), t0 + Duration::from_millis(40)); // released soon after
        assert_eq!(
            s.due(t0 + Duration::from_millis(200)),
            None,
            "back to the original value, nothing to write at all"
        );
    }

    #[test]
    fn release_writes_layer0_back() {
        let t0 = Instant::now();
        let mut s = LightingScheduler::new();
        s.note(Some(l(1)), t0);
        assert_eq!(s.due(t0 + DEBOUNCE), Some(l(1)));
        s.written(l(1));
        s.note(Some(l(2)), t0 + Duration::from_secs(1));
        assert_eq!(s.due(t0 + Duration::from_secs(1) + DEBOUNCE), Some(l(2)));
        s.written(l(2));
        s.note(Some(l(1)), t0 + Duration::from_secs(2));
        assert_eq!(s.due(t0 + Duration::from_secs(2) + DEBOUNCE), Some(l(1)));
    }

    #[test]
    fn failure_forgets_last_written_so_the_next_change_retries() {
        let t0 = Instant::now();
        let mut s = LightingScheduler::new();
        s.note(Some(l(3)), t0);
        assert_eq!(s.due(t0 + DEBOUNCE), Some(l(3)));
        s.failed_now(t0 + DEBOUNCE);
        assert_eq!(
            s.due(t0 + Duration::from_secs(1)),
            None,
            "no automatic retry storm after a failure"
        );
        s.note(Some(l(3)), t0 + Duration::from_secs(2));
        assert_eq!(
            s.due(t0 + Duration::from_secs(2) + DEBOUNCE),
            None,
            "the same value is not retried during the backoff, even with another key press"
        );
        s.note(Some(l(3)), t0 + RETRY_BACKOFF + Duration::from_secs(1));
        assert_eq!(
            s.due(t0 + RETRY_BACKOFF + Duration::from_secs(1) + DEBOUNCE),
            Some(l(3)),
            "retry once the backoff has passed"
        );
    }

    #[test]
    fn a_changed_value_is_written_even_inside_the_backoff() {
        let t0 = Instant::now();
        let mut s = LightingScheduler::new();
        s.note(Some(l(3)), t0);
        assert_eq!(s.due(t0 + DEBOUNCE), Some(l(3)));
        s.failed_now(t0 + DEBOUNCE);
        s.note(Some(l(4)), t0 + Duration::from_secs(1));
        assert_eq!(
            s.due(t0 + Duration::from_secs(1) + DEBOUNCE),
            Some(l(4)),
            "write immediately when the layer really changed"
        );
    }
}
