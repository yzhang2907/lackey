//! Gesture state machine: turns press / release events of the six controls into actions.
//!
//! Monotonic time is injected by the caller; this reads no system clock, touches no device and
//! emits no events. It corresponds line by line to olanzi's `GestureRouter`, with the behavior
//! guaranteed by the same test suite; locked layers (TG / TO) and one-shot layers (OSL) are lackey
//! extensions.

use std::collections::{BTreeMap, BTreeSet};

use lackey_proto::{Control, MouseCode, VendorKeyEvent};

use crate::action::{HostAction, KeyEntry};
use crate::keymap::{ControlActionMap, HostKeymap, LongPressBehavior};

/// Output of the state machine; actual key emission, permissions and shared modifiers are up to the
/// adapter layer.
#[derive(Debug, Clone, PartialEq)]
pub enum Transition {
    /// Press a set of keyboard entries.
    Begin { index: u8, entries: Vec<KeyEntry> },
    /// Release the entries this control pressed earlier.
    End { index: u8 },
    /// Run a non-keyboard action once (switch app, macro).
    Execute { index: u8, action: HostAction },
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Phase {
    Pressing { start: f64, second: bool },
    Waiting { deadline: f64 },
    Holding(u64),
    Layer(u8),
    Burst,
    Completed,
}

#[derive(Debug, Clone, PartialEq)]
struct KeyboardJob {
    id: u64,
    entries: Vec<KeyEntry>,
    count: u32,
    hold: bool,
    long_burst: bool,
}

#[derive(Debug, Clone, PartialEq)]
struct Playback {
    job: KeyboardJob,
    down: bool,
    remaining: u32,
    deadline: f64,
}

/// Hold time and gap of a burst (seconds).
const BURST_DOWN: f64 = 0.04;
const BURST_GAP: f64 = 0.08;

/// Once a one-shot layer is in use by knob turning, how long the knob must stop before that run of
/// turning ends (seconds).
const ONE_SHOT_TURN_GAP: f64 = 1.0;

/// State of the one-shot layer (OSL).
#[derive(Debug, Clone, Copy, PartialEq)]
enum OneShot {
    /// Waiting for the next key press or the next run of knob turning.
    Armed(u8),
    /// In use by a run of knob turning: each notch extends it, and it falls back at `until`.
    Turning { layer: u8, until: f64 },
}

impl OneShot {
    const fn layer(self) -> u8 {
        match self {
            OneShot::Armed(layer) | OneShot::Turning { layer, .. } => layer,
        }
    }
}

/// Gesture router.
#[derive(Debug, Default)]
pub struct GestureRouter {
    /// At most one running action and sixteen pending actions per control; new triggers are dropped
    /// when the queue is full.
    configuration: Option<HostKeymap>,
    // Each gesture round keeps a fixed snapshot of its actions, so layer changes do not rewrite
    // holds, double-press waits or burst queues.
    snapshots: BTreeMap<u8, ControlActionMap>,
    layer_owners: BTreeMap<u8, u8>,
    // Layers locked by TG / TO, not owned by any held key; kept across disconnects and idling,
    // cleared only by a config change.
    locked: BTreeSet<u8>,
    one_shot: Option<OneShot>,
    phases: BTreeMap<u8, Phase>,
    playback: BTreeMap<u8, Playback>,
    queues: BTreeMap<u8, Vec<KeyboardJob>>,
    /// Toggle hold: control → the hold task it has locked. Physical release does not affect it;
    /// only the next press of the same control ends it.
    latched: BTreeMap<u8, u64>,
    next_job_id: u64,
    physical_down: BTreeSet<u8>,
    quarantined: BTreeSet<u8>,
    last_time: f64,
}

impl GestureRouter {
    /// Maximum pending queue length per control.
    pub const MAX_QUEUED_ACTIONS: usize = 16;

    /// Create a router without a config; all events are ignored until it has one.
    pub fn new() -> GestureRouter {
        GestureRouter::default()
    }

    /// Currently active layers (ascending): the union of held MO layers, locked TG / TO layers and
    /// the one-shot OSL layer.
    pub fn active_layers(&self) -> Vec<u8> {
        let layers: BTreeSet<u8> = self
            .layer_owners
            .values()
            .copied()
            .chain(self.locked.iter().copied())
            .chain(self.one_shot.map(OneShot::layer))
            .collect();
        layers.into_iter().collect()
    }

    /// Controls that are physically pressed (ascending); knob turns are never included.
    pub fn pressed(&self) -> impl Iterator<Item = u8> + '_ {
        self.physical_down.iter().copied()
    }

    /// Controls whose toggle hold is on (ascending).
    pub fn toggle_held(&self) -> impl Iterator<Item = u8> + '_ {
        self.latched.keys().copied()
    }

    /// Switch configs: an identical config changes nothing; otherwise cancel all actions in
    /// progress, clear the locked layers and quarantine controls that are still held.
    pub fn configure(&mut self, configuration: Option<HostKeymap>) -> Vec<Transition> {
        if self.configuration == configuration {
            return Vec::new();
        }
        let releases = self.cancel(true);
        self.locked.clear();
        self.configuration = configuration;
        releases
    }

    /// Cancel all actions in progress; when `quarantine` is true, physical keys still held must be
    /// released before new actions are accepted. Locked layers are kept, the one-shot layer is
    /// dropped, and all toggle holds are released.
    pub fn cancel(&mut self, quarantine: bool) -> Vec<Transition> {
        let releases: Vec<Transition> = self
            .playback
            .iter()
            .filter(|(_, p)| p.down)
            .map(|(index, _)| Transition::End { index: *index })
            .collect();
        self.phases.clear();
        self.snapshots.clear();
        self.layer_owners.clear();
        self.one_shot = None;
        self.playback.clear();
        self.queues.clear();
        self.latched.clear();
        if quarantine {
            self.quarantined.extend(self.physical_down.iter().copied());
        } else {
            self.physical_down.clear();
            self.quarantined.clear();
        }
        releases
    }

    /// A failed emission cancels only that control's further scheduling; other controls keep
    /// ownership of what they really hold. No `End` is produced: `KeyBridge` itself sends the up
    /// events for keys the failed control has already pressed.
    pub fn cancel_index(&mut self, index: u8) {
        self.finish(index);
        self.layer_owners.remove(&index);
        self.playback.remove(&index);
        self.queues.remove(&index);
        self.latched.remove(&index);
        if self.physical_down.contains(&index) {
            self.quarantined.insert(index);
        }
    }

    /// While suspended, only record the physical state: keys held must be released first after
    /// resuming.
    pub fn observe_while_suspended(&mut self, event: VendorKeyEvent) {
        let index = event.control.index();
        if index >= 4 {
            return;
        }
        if event.pressed {
            self.physical_down.insert(index);
            self.quarantined.insert(index);
        } else {
            self.physical_down.remove(&index);
            self.quarantined.remove(&index);
        }
    }

    /// Advance to time `now`, emitting due presses, long presses and burst edges.
    pub fn advance(&mut self, now: f64) -> Vec<Transition> {
        let time = self.monotonic(now);
        let Some(configuration) = self.configuration.clone() else {
            return Vec::new();
        };
        if matches!(self.one_shot, Some(OneShot::Turning { until, .. }) if time >= until) {
            self.one_shot = None;
        }
        let mut transitions = Vec::new();
        let indices: Vec<u8> = self.phases.keys().copied().collect();
        for index in indices {
            let Some(control) = self.snapshots.get(&index).cloned() else {
                continue;
            };
            match self.phases.get(&index).copied() {
                Some(Phase::Waiting { deadline }) if time >= deadline => {
                    self.finish(index);
                    transitions.extend(self.trigger(
                        index,
                        control.effective_press(),
                        control.press_behavior,
                        control.press_tap_count,
                    ));
                }
                Some(Phase::Pressing { start, .. })
                    if time >= start + configuration.long_press_threshold =>
                {
                    let Some(action) = control.effective_long_press() else {
                        continue;
                    };
                    match action {
                        HostAction::MomentaryLayer(target) => {
                            self.layer_owners.insert(index, target);
                            self.phases.insert(index, Phase::Layer(target));
                        }
                        layer @ (HostAction::ToggleLayer(_)
                        | HostAction::ToLayer(_)
                        | HostAction::OneShotLayer(_)) => {
                            self.phases.insert(index, Phase::Completed);
                            self.switch_layer(layer);
                        }
                        HostAction::Keyboard(entries) => {
                            if control.long_press_behavior == LongPressBehavior::Hold {
                                let (id, t) = self.enqueue(index, entries, 1, true, false);
                                self.phases
                                    .insert(index, id.map_or(Phase::Completed, Phase::Holding));
                                transitions.extend(t);
                            } else if control.long_press_behavior == LongPressBehavior::Toggle {
                                self.phases.insert(index, Phase::Completed);
                                transitions.extend(self.trigger(
                                    index,
                                    HostAction::Keyboard(entries),
                                    LongPressBehavior::Toggle,
                                    1,
                                ));
                            } else {
                                let burst = control.long_press_behavior == LongPressBehavior::Burst;
                                self.phases.insert(
                                    index,
                                    if burst {
                                        Phase::Burst
                                    } else {
                                        Phase::Completed
                                    },
                                );
                                let count = if burst {
                                    control.long_press_tap_count
                                } else {
                                    1
                                };
                                let (id, t) = self.enqueue(index, entries, count, false, burst);
                                if id.is_none() {
                                    self.phases.insert(index, Phase::Completed);
                                }
                                transitions.extend(t);
                            }
                        }
                        other => {
                            self.phases.insert(index, Phase::Completed);
                            transitions.push(Transition::Execute {
                                index,
                                action: other,
                            });
                        }
                    }
                }
                _ => {}
            }
        }
        // Each advance takes at most one burst edge; the next deadline is relative to the actual
        // execution time, with no catching up on a backlog of pulses.
        let indices: Vec<u8> = self.playback.keys().copied().collect();
        for index in indices {
            let Some(mut current) = self.playback.get(&index).cloned() else {
                continue;
            };
            if time < current.deadline {
                continue;
            }
            if current.down {
                transitions.push(Transition::End { index });
                if current.remaining == 0 {
                    self.complete(&current.job, index);
                    self.schedule_next(index, time + BURST_GAP);
                } else {
                    current.down = false;
                    current.deadline = time + BURST_GAP;
                    self.playback.insert(index, current);
                }
            } else {
                transitions.push(Transition::Begin {
                    index,
                    entries: current.job.entries.clone(),
                });
                if current.job.hold {
                    current.down = true;
                    current.deadline = f64::INFINITY;
                    self.playback.insert(index, current);
                } else if current.job.count == 1 {
                    // A queued single tap is still a complete down/up pair.
                    transitions.push(Transition::End { index });
                    self.complete(&current.job, index);
                    self.schedule_next(index, time + BURST_GAP);
                } else {
                    current.down = true;
                    current.remaining -= 1;
                    current.deadline = time + BURST_DOWN;
                    self.playback.insert(index, current);
                }
            }
        }
        transitions
    }

    /// Receive a physical event.
    pub fn receive(&mut self, event: VendorKeyEvent, now: f64) -> Vec<Transition> {
        // Handle due actions first: a down exactly at the double-press deadline belongs to the next
        // round, and this must not depend on callback order.
        let mut transitions = self.advance(now);
        let time = self.last_time;
        let index = event.control.index();
        if self.configuration.is_none() {
            return transitions;
        }
        if event.control.is_rotation() {
            if event.pressed {
                // The one-shot layer is used by this run of turning: every notch extends it, and
                // advance takes it back after the knob stops.
                if let Some(one_shot) = self.one_shot {
                    self.one_shot = Some(OneShot::Turning {
                        layer: one_shot.layer(),
                        until: time + ONE_SHOT_TURN_GAP,
                    });
                }
                if let Some(control) = self.selected_control(index) {
                    transitions.extend(self.trigger(
                        index,
                        control.effective_press(),
                        control.press_behavior,
                        control.press_tap_count,
                    ));
                }
            }
            return transitions;
        }
        if event.pressed {
            if !self.physical_down.insert(index) || self.quarantined.contains(&index) {
                return transitions;
            }
            // A control in toggle hold: this press only releases it, before bursts and layer
            // switches; it leaves no gesture state, so the matching release has nothing to do.
            if let Some(id) = self.latched.remove(&index) {
                transitions.extend(self.release_hold(index, id));
                return transitions;
            }
            if matches!(self.phases.get(&index), Some(Phase::Burst)) {
                // Pressing again must not start a second round of a long-press burst; layer
                // switches still follow the new physical hold state.
                if let Some(HostAction::MomentaryLayer(target)) =
                    self.snapshots.get(&index).map(|c| c.effective_press())
                {
                    self.layer_owners.insert(index, target);
                }
                return transitions;
            }
            let control = if let (Some(Phase::Waiting { .. }), Some(snapshot)) =
                (self.phases.get(&index), self.snapshots.get(&index))
            {
                snapshot.clone()
            } else {
                // A new gesture round: a one-shot layer in use by turning ends here, and a waiting
                // one is used up by this press.
                if matches!(self.one_shot, Some(OneShot::Turning { .. })) {
                    self.one_shot = None;
                }
                let Some(selected) = self.selected_control(index) else {
                    return transitions;
                };
                self.one_shot = None;
                self.snapshots.insert(index, selected.clone());
                selected
            };
            let press = control.effective_press();
            let double = control.effective_double_press();
            let long = control.effective_long_press();
            if let HostAction::MomentaryLayer(target) = press {
                self.layer_owners.insert(index, target);
                let phase = if long.is_none() {
                    Phase::Layer(target)
                } else {
                    Phase::Pressing {
                        start: time,
                        second: false,
                    }
                };
                self.phases.insert(index, phase);
            } else if double.is_none() && long.is_none() {
                match press {
                    HostAction::Keyboard(entries)
                        if control.press_behavior == LongPressBehavior::Hold =>
                    {
                        let (id, t) = self.enqueue(index, entries, 1, true, false);
                        self.phases
                            .insert(index, id.map_or(Phase::Completed, Phase::Holding));
                        transitions.extend(t);
                    }
                    press => {
                        self.phases.insert(index, Phase::Completed);
                        transitions.extend(self.trigger(
                            index,
                            press,
                            control.press_behavior,
                            control.press_tap_count,
                        ));
                    }
                }
            } else {
                let second = matches!(self.phases.get(&index), Some(Phase::Waiting { .. }));
                self.phases.insert(
                    index,
                    Phase::Pressing {
                        start: time,
                        second,
                    },
                );
            }
        } else {
            let was_down = self.physical_down.remove(&index);
            self.layer_owners.remove(&index);
            if self.quarantined.remove(&index) {
                return transitions;
            }
            let Some(control) = self.snapshots.get(&index).cloned() else {
                return transitions;
            };
            if !was_down {
                return transitions;
            }
            match self.phases.get(&index).copied() {
                Some(Phase::Layer(_)) | Some(Phase::Completed) => self.finish(index),
                Some(Phase::Holding(id)) => {
                    self.finish(index);
                    transitions.extend(self.release_hold(index, id));
                }
                Some(Phase::Pressing { second, .. }) => {
                    let double = control.effective_double_press();
                    if let (true, Some(action)) = (second, double.clone()) {
                        self.finish(index);
                        transitions.extend(self.trigger(
                            index,
                            action,
                            control.double_press_behavior,
                            control.double_press_tap_count,
                        ));
                    } else if double.is_some() {
                        let deadline = time
                            + self
                                .configuration
                                .as_ref()
                                .map_or(0.0, |c| c.double_press_window);
                        self.phases.insert(index, Phase::Waiting { deadline });
                    } else {
                        self.finish(index);
                        transitions.extend(self.trigger(
                            index,
                            control.effective_press(),
                            control.press_behavior,
                            control.press_tap_count,
                        ));
                    }
                }
                _ => {}
            }
        }
        transitions
    }

    fn trigger(
        &mut self,
        index: u8,
        action: HostAction,
        behavior: LongPressBehavior,
        count: u32,
    ) -> Vec<Transition> {
        match action {
            HostAction::MomentaryLayer(_) => Vec::new(),
            layer @ (HostAction::ToggleLayer(_)
            | HostAction::ToLayer(_)
            | HostAction::OneShotLayer(_)) => {
                self.switch_layer(layer);
                Vec::new()
            }
            // A released press / double press or a knob turn cannot stay held; the old hold setting
            // is still interpreted as one tap.
            HostAction::Keyboard(entries) => {
                // Validation already rejects turns; block them here again, because a turn has no
                // "next press" to end the hold.
                if behavior == LongPressBehavior::Toggle && index < 4 && holdable(&entries) {
                    let (id, transitions) = self.enqueue(index, entries, 1, true, false);
                    if let Some(id) = id {
                        self.latched.insert(index, id);
                    }
                    return transitions;
                }
                let count = if behavior == LongPressBehavior::Burst {
                    count
                } else {
                    1
                };
                self.enqueue(index, entries, count, false, false).1
            }
            other => vec![Transition::Execute {
                index,
                action: other,
            }],
        }
    }

    fn enqueue(
        &mut self,
        index: u8,
        entries: Vec<KeyEntry>,
        count: u32,
        hold: bool,
        long_burst: bool,
    ) -> (Option<u64>, Vec<Transition>) {
        let queued = self.queues.get(&index).map_or(0, Vec::len);
        if self.playback.contains_key(&index) && queued >= Self::MAX_QUEUED_ACTIONS {
            return (None, Vec::new());
        }
        self.next_job_id = self.next_job_id.wrapping_add(1);
        let job = KeyboardJob {
            id: self.next_job_id,
            entries: entries.clone(),
            count,
            hold,
            long_burst,
        };
        if self.playback.contains_key(&index) {
            self.queues.entry(index).or_default().push(job);
            return (Some(self.next_job_id), Vec::new());
        }
        if !hold && count == 1 {
            return (
                Some(job.id),
                vec![
                    Transition::Begin { index, entries },
                    Transition::End { index },
                ],
            );
        }
        let id = job.id;
        self.playback.insert(
            index,
            Playback {
                job,
                down: true,
                remaining: count - 1,
                deadline: if hold {
                    f64::INFINITY
                } else {
                    self.last_time + BURST_DOWN
                },
            },
        );
        (Some(id), vec![Transition::Begin { index, entries }])
    }

    fn release_hold(&mut self, index: u8, id: u64) -> Vec<Transition> {
        // A hold released while queued is not started, and must not release the same control when
        // it is held by another action.
        if let Some(current) = self.playback.get(&index) {
            if current.job.id == id {
                let down = current.down;
                self.schedule_next(index, self.last_time + BURST_GAP);
                return if down {
                    vec![Transition::End { index }]
                } else {
                    Vec::new()
                };
            }
        }
        if let Some(queue) = self.queues.get_mut(&index) {
            queue.retain(|job| job.id != id);
        }
        Vec::new()
    }

    fn complete(&mut self, job: &KeyboardJob, index: u8) {
        if !job.long_burst {
            return;
        }
        if self.physical_down.contains(&index) {
            self.phases.insert(index, Phase::Completed);
        } else {
            self.finish(index);
        }
    }

    fn schedule_next(&mut self, index: u8, deadline: f64) {
        let next = self.queues.get_mut(&index).and_then(|q| {
            if q.is_empty() {
                None
            } else {
                Some(q.remove(0))
            }
        });
        match next {
            Some(job) => {
                let count = job.count;
                self.playback.insert(
                    index,
                    Playback {
                        job,
                        down: false,
                        remaining: count,
                        deadline,
                    },
                );
            }
            None => {
                self.playback.remove(&index);
                self.queues.remove(&index);
            }
        }
    }

    fn finish(&mut self, index: u8) {
        self.phases.remove(&index);
        self.snapshots.remove(&index);
    }

    /// TG / TO / OSL: only change the locked or one-shot layers, with no transitions. TO does not
    /// take back an MO that is held.
    fn switch_layer(&mut self, action: HostAction) {
        match action {
            HostAction::ToggleLayer(layer) => {
                if !self.locked.remove(&layer) {
                    self.locked.insert(layer);
                }
            }
            HostAction::ToLayer(layer) => {
                self.locked.clear();
                self.one_shot = None;
                if layer != 0 {
                    self.locked.insert(layer);
                }
            }
            HostAction::OneShotLayer(layer) => self.one_shot = Some(OneShot::Armed(layer)),
            _ => {}
        }
    }

    fn selected_control(&self, index: u8) -> Option<ControlActionMap> {
        let configuration = self.configuration.as_ref()?;
        let mut resolved = configuration.resolved_control(index, &self.active_layers())?;
        let press = resolved.effective_press();
        resolved.press_action = Some(configuration.resolve(&press).unwrap_or(press));
        resolved.double_press_action = resolved
            .effective_double_press()
            .map(|a| configuration.resolve(&a).unwrap_or(a));
        resolved.long_press_action = resolved
            .effective_long_press()
            .map(|a| configuration.resolve(&a).unwrap_or(a));
        Some(resolved)
    }

    fn monotonic(&mut self, now: f64) -> f64 {
        if now.is_finite() {
            self.last_time = self.last_time.max(now);
        }
        self.last_time
    }
}

/// Whether there is a key that can stay held: no-action and wheel entries have none. An empty lock
/// would occupy the control forever and block the idle hand-back.
fn holdable(entries: &[KeyEntry]) -> bool {
    entries.iter().any(|e| match e.mouse_code() {
        Some(code) => matches!(code, MouseCode::Button(_)),
        None => e.code != 0,
    })
}

/// Build an event; shared by tests and the adapter layer.
pub fn event(index: u8, pressed: bool) -> VendorKeyEvent {
    VendorKeyEvent {
        control: Control::from_index(index).expect("index 0–5"),
        pressed,
        action: 0,
    }
}
