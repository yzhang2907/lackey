//! Scheduling of per-layer backlight writes: 100 ms debounce, writing to the device only when the
//! effective backlight changes, one request at a time.
use std::collections::VecDeque;
use std::time::{Duration, Instant};

use lackey_host::LayerLighting;

// Wired up in the device thread (see refresh_layers in worker/keymap.rs and the connection loop in
// worker/session.rs).
pub(crate) const DEBOUNCE: Duration = Duration::from_millis(100);
/// How long after its last notch the knob still counts as turning. A notch is only a pulse, and a
/// whole run of turning takes one write to light up and one to go dark.
pub(crate) const TURN_LINGER: Duration = Duration::from_millis(300);
/// After a failed write, wait this long before trying again. Only a change of the layer's own record
/// is written sooner; a trigger that goes on or off is not.
pub(crate) const RETRY_BACKOFF: Duration = Duration::from_secs(10);

/// The device's global light mode is the master switch: the per-layer backlight is written only in
/// "working" (2); "all off" (0) / "all on" (1) is the user's choice, and the runtime does
/// not override it.
pub(crate) fn layer_backlight_allowed(global_mode: u8) -> bool {
    global_mode == 2
}

/// The next request to the device; its result goes back to the scheduler.
#[derive(Debug, PartialEq)]
pub(crate) enum Step {
    /// Read the current record and pass the writes that lead to these lights to
    /// [`LightingScheduler::planned`].
    Plan(LayerLighting),
    /// Send this frame, then call [`LightingScheduler::acknowledged`].
    Write(Vec<u8>),
}

/// A backlight on its way to the device, which may hold any part of it by now.
struct InFlight {
    target: LayerLighting,
    /// The layer's record at the start; see [`LightingScheduler::note`].
    record: Option<LayerLighting>,
    writes: VecDeque<Vec<u8>>,
}

/// Turns "the lights should change" into "what to send, and when".
///
/// Every request waits for its reply, so the device thread sends one per round of its loop and
/// handles keys and knob notches in between.
#[derive(Default)]
pub(crate) struct LightingScheduler {
    /// The effective backlight there should be now; `None` = leave the lights alone.
    desired: Option<LayerLighting>,
    /// The layer's record that `desired` comes from, with its triggers unresolved.
    record: Option<LayerLighting>,
    /// When to write `desired`; `None` = nothing to do.
    due_at: Option<Instant>,
    in_flight: Option<InFlight>,
    /// What the device shows; `None` = unknown.
    last_written: Option<LayerLighting>,
    /// End of the backoff after a failure; cleared by a success.
    retry_at: Option<Instant>,
}

impl LightingScheduler {
    pub(crate) fn new() -> Self {
        LightingScheduler::default()
    }

    /// Record what the lights should be now, and the layer's record it was resolved from. A changed
    /// value restarts the debounce; an unchanged one is scheduled only if the device does not have
    /// it. During the backoff, only a changed record is written before the backoff ends.
    pub(crate) fn note(
        &mut self,
        desired: Option<LayerLighting>,
        record: Option<LayerLighting>,
        now: Instant,
    ) {
        let record_changed = record != self.record;
        self.record = record;
        let known = desired == self.last_written
            || self.in_flight.as_ref().map(|f| f.target) == desired
            || self.due_at.is_some();
        if desired == self.desired && (known || desired.is_none()) {
            return;
        }
        self.desired = desired;
        let debounced = now + DEBOUNCE;
        self.due_at = Some(match (self.retry_at, self.due_at) {
            // A changed record that is still waiting for its debounce stays ahead of the backoff.
            (Some(retry_at), Some(due_at)) if due_at < retry_at => debounced,
            (Some(retry_at), _) if !record_changed => debounced.max(retry_at),
            _ => debounced,
        });
    }

    /// The next request to send, if any. A new value replaces a write in progress, which starts
    /// over from a fresh read.
    pub(crate) fn step(&mut self, now: Instant) -> Option<Step> {
        if self.due_at.is_some_and(|t| now >= t) {
            self.due_at = None;
            let current = match &self.in_flight {
                Some(f) => Some(f.target),
                None => self.last_written,
            };
            if let Some(target) = self.desired.filter(|d| Some(*d) != current) {
                self.last_written = None;
                self.in_flight = Some(InFlight {
                    target,
                    record: self.record,
                    writes: VecDeque::new(),
                });
                return Some(Step::Plan(target));
            }
        }
        let frame = self.in_flight.as_ref()?.writes.front()?;
        Some(Step::Write(frame.clone()))
    }

    /// The writes for the last [`Step::Plan`]; none = the device needs no change.
    pub(crate) fn planned(&mut self, writes: Vec<Vec<u8>>) {
        if let Some(f) = self.in_flight.as_mut() {
            f.writes = writes.into();
        }
        self.finish_if_done();
    }

    /// The device has confirmed the last [`Step::Write`].
    pub(crate) fn acknowledged(&mut self) {
        if let Some(f) = self.in_flight.as_mut() {
            f.writes.pop_front();
        }
        self.finish_if_done();
    }

    fn finish_if_done(&mut self) {
        if let Some(done) = self.in_flight.take_if(|f| f.writes.is_empty()) {
            self.last_written = Some(done.target);
            self.retry_at = None;
        }
    }

    /// The last step failed: try again after the backoff. Returns whether to report it, which is
    /// once until a write succeeds.
    pub(crate) fn failed(&mut self, now: Instant) -> bool {
        let first = self.retry_at.is_none();
        let retry_at = now + RETRY_BACKOFF;
        self.retry_at = Some(retry_at);
        self.last_written = None;
        // A record that changed while this one was being written keeps its own time.
        let record_changed = self
            .in_flight
            .take()
            .is_some_and(|f| f.record != self.record);
        if self.due_at.is_none() || !record_changed {
            self.due_at = Some(retry_at);
        }
        first
    }

    /// Whether a write is in progress.
    pub(crate) fn busy(&self) -> bool {
        self.in_flight.is_some()
    }

    /// The device cannot be written for now: a write in progress starts over once it can.
    pub(crate) fn interrupt(&mut self, now: Instant) {
        if self.in_flight.take().is_some() {
            self.due_at.get_or_insert(now);
        }
    }

    /// What the device shows is unknown, after a reconnect or a change made elsewhere (the Lights
    /// page writes the mode directly): the next `note` schedules a write.
    pub(crate) fn forget(&mut self) {
        self.in_flight = None;
        self.last_written = None;
        self.due_at = None;
        self.retry_at = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lackey_host::{LightEffect, LightMode};

    const MS: Duration = Duration::from_millis(1);

    fn l(b: u8) -> LayerLighting {
        LayerLighting {
            lights: [LightEffect {
                mode: LightMode::Solid,
                brightness: b,
            }; 4],
        }
    }

    /// Notes a value of a layer whose record is always the same, as a trigger does.
    fn trigger(s: &mut LightingScheduler, b: u8, now: Instant) {
        s.note(Some(l(b)), Some(l(0)), now);
    }

    /// Notes a value that is the layer's own record.
    fn layer(s: &mut LightingScheduler, b: u8, now: Instant) {
        s.note(Some(l(b)), Some(l(b)), now);
    }

    /// Runs a write that is due to its end, in two frames.
    fn write(s: &mut LightingScheduler, b: u8, now: Instant) {
        assert_eq!(s.step(now), Some(Step::Plan(l(b))));
        s.planned(vec![vec![1], vec![2]]);
        for frame in [1, 2] {
            assert_eq!(s.step(now), Some(Step::Write(vec![frame])));
            s.acknowledged();
        }
        assert!(!s.busy());
        assert_eq!(s.step(now), None);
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
        s.note(None, None, t0);
        assert_eq!(s.step(t0 + Duration::from_secs(1)), None);
    }

    #[test]
    fn writes_once_after_debounce_and_not_again_for_the_same_value() {
        let t0 = Instant::now();
        let mut s = LightingScheduler::new();
        layer(&mut s, 5, t0);
        assert_eq!(s.step(t0 + 50 * MS), None, "debounce not over yet");
        write(&mut s, 5, t0 + DEBOUNCE);
        layer(&mut s, 5, t0 + 300 * MS);
        assert_eq!(
            s.step(t0 + 500 * MS),
            None,
            "an unchanged value is not written again"
        );
    }

    #[test]
    fn press_and_quick_release_collapse_into_no_write() {
        let t0 = Instant::now();
        let mut s = LightingScheduler::new();
        layer(&mut s, 1, t0);
        write(&mut s, 1, t0 + DEBOUNCE);
        layer(&mut s, 2, t0 + 200 * MS); // MO pressed
        layer(&mut s, 1, t0 + 240 * MS); // released soon after
        assert_eq!(
            s.step(t0 + 500 * MS),
            None,
            "back to the original value, nothing to write at all"
        );
    }

    #[test]
    fn release_writes_layer0_back() {
        let t0 = Instant::now();
        let mut s = LightingScheduler::new();
        for (seconds, value) in [(0, 1), (1, 2), (2, 1)] {
            let t = t0 + Duration::from_secs(seconds);
            layer(&mut s, value, t);
            write(&mut s, value, t + DEBOUNCE);
        }
    }

    #[test]
    fn a_new_value_replaces_a_write_in_progress() {
        let t0 = Instant::now();
        let mut s = LightingScheduler::new();
        trigger(&mut s, 1, t0);
        write(&mut s, 1, t0 + DEBOUNCE);
        let t1 = t0 + Duration::from_secs(1);
        trigger(&mut s, 2, t1);
        assert_eq!(s.step(t1 + DEBOUNCE), Some(Step::Plan(l(2))));
        s.planned(vec![vec![1], vec![2]]);
        trigger(&mut s, 1, t1 + DEBOUNCE);
        assert_eq!(
            s.step(t1 + DEBOUNCE),
            Some(Step::Write(vec![1])),
            "goes on during the debounce"
        );
        s.acknowledged();
        // The device already has a part of 2, so 1 is written again although it was there before.
        write(&mut s, 1, t1 + 2 * DEBOUNCE);
    }

    #[test]
    fn going_back_to_the_value_in_progress_does_not_restart_it() {
        let t0 = Instant::now();
        let mut s = LightingScheduler::new();
        trigger(&mut s, 2, t0);
        assert_eq!(s.step(t0 + DEBOUNCE), Some(Step::Plan(l(2))));
        s.planned(vec![vec![1]]);
        trigger(&mut s, 1, t0 + DEBOUNCE);
        trigger(&mut s, 2, t0 + DEBOUNCE + MS);
        assert_eq!(s.step(t0 + 3 * DEBOUNCE), Some(Step::Write(vec![1])));
    }

    #[test]
    fn a_failed_write_is_tried_again_without_another_event() {
        let t0 = Instant::now();
        let mut s = LightingScheduler::new();
        trigger(&mut s, 3, t0);
        assert_eq!(s.step(t0 + DEBOUNCE), Some(Step::Plan(l(3))));
        let t1 = t0 + DEBOUNCE;
        assert!(s.failed(t1));
        assert_eq!(s.step(t1 + RETRY_BACKOFF - MS), None);
        assert_eq!(s.step(t1 + RETRY_BACKOFF), Some(Step::Plan(l(3))));
        let t2 = t1 + RETRY_BACKOFF;
        assert!(!s.failed(t2), "the same trouble is reported once");
        write(&mut s, 3, t2 + RETRY_BACKOFF);
        trigger(&mut s, 4, t2 + 2 * RETRY_BACKOFF);
        s.step(t2 + 3 * RETRY_BACKOFF);
        assert!(s.failed(t2 + 3 * RETRY_BACKOFF), "reported again");
    }

    #[test]
    fn a_trigger_waits_for_the_backoff_and_a_layer_change_does_not() {
        let t0 = Instant::now();
        let t1 = t0 + DEBOUNCE;
        let failed = || {
            let mut s = LightingScheduler::new();
            trigger(&mut s, 3, t0);
            s.step(t1);
            s.failed(t1);
            s
        };
        let mut s = failed();
        trigger(&mut s, 4, t1 + MS);
        assert_eq!(s.step(t1 + RETRY_BACKOFF - MS), None);
        write(&mut s, 4, t1 + RETRY_BACKOFF);
        let mut s = failed();
        layer(&mut s, 4, t1 + MS);
        s.note(Some(l(5)), Some(l(4)), t1 + 2 * MS); // a trigger on the new layer
        write(&mut s, 5, t1 + 2 * MS + DEBOUNCE);
    }

    #[test]
    fn a_layer_change_during_a_write_that_fails_is_not_delayed() {
        let t0 = Instant::now();
        let t1 = t0 + DEBOUNCE;
        let mut s = LightingScheduler::new();
        layer(&mut s, 3, t0);
        s.step(t1);
        layer(&mut s, 4, t1);
        s.failed(t1);
        write(&mut s, 4, t1 + DEBOUNCE);
    }

    #[test]
    fn an_interrupted_write_starts_over() {
        let t0 = Instant::now();
        let mut s = LightingScheduler::new();
        s.interrupt(t0);
        assert_eq!(s.step(t0), None, "nothing was in progress");
        layer(&mut s, 3, t0);
        s.step(t0 + DEBOUNCE);
        s.planned(vec![vec![1], vec![2]]);
        s.interrupt(t0 + DEBOUNCE);
        write(&mut s, 3, t0 + DEBOUNCE);
    }

    #[test]
    fn forgetting_writes_the_same_value_again_at_once() {
        let t0 = Instant::now();
        let mut s = LightingScheduler::new();
        layer(&mut s, 3, t0);
        write(&mut s, 3, t0 + DEBOUNCE);
        s.forget();
        layer(&mut s, 3, t0 + 200 * MS);
        write(&mut s, 3, t0 + 200 * MS + DEBOUNCE);
    }
}
