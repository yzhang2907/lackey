//! Turns the gesture state machine's [`Transition`]s into injection calls, and remembers what each
//! control is holding.
//!
//! Same as olanzi's `VendorKeyBridge`: when several controls hold the same key at once, it is
//! really pressed only on the first press and really released only on the last release; if
//! injection fails for a control, only that control is cancelled, and sending the up events is
//! retried.

use std::collections::BTreeMap;

use lackey_host::{HostAction, KeyEntry, Transition};

use crate::{Error, Injector};

/// Result of one `apply`.
#[derive(Debug, Default)]
pub struct Applied {
    /// Non-keyboard actions for the upper layer to run (switch app, macro).
    pub execute: Vec<(u8, HostAction)>,
    /// Controls whose injection failed, with the errors; the state machine should call
    /// `cancel_index` for them.
    pub failures: Vec<(u8, Error)>,
}

/// Key holding state.
#[derive(Debug, Default)]
pub struct KeyBridge {
    held: BTreeMap<u8, Vec<KeyEntry>>,
    pending_release: Vec<u8>,
    /// Number of edges injected successfully.
    pub events: u64,
}

impl KeyBridge {
    /// Create.
    pub fn new() -> KeyBridge {
        KeyBridge::default()
    }

    /// Whether any control is currently holding a key.
    pub fn is_holding(&self) -> bool {
        !self.held.is_empty()
    }

    /// Apply a batch of transitions.
    pub fn apply(&mut self, injector: &mut dyn Injector, transitions: Vec<Transition>) -> Applied {
        let mut applied = Applied::default();
        self.retry_releases(injector, &mut applied);
        for transition in transitions {
            let result = match &transition {
                Transition::Execute { index, action } => {
                    applied.execute.push((*index, action.clone()));
                    Ok(())
                }
                Transition::Begin { index, entries } => self.press(injector, *index, entries),
                Transition::End { index } => self.release(injector, *index),
            };
            if let Err(e) = result {
                let index = match transition {
                    Transition::Begin { index, .. }
                    | Transition::End { index }
                    | Transition::Execute { index, .. } => index,
                };
                applied.failures.push((index, e));
            }
        }
        applied
    }

    fn others(&self, index: u8) -> Vec<KeyEntry> {
        self.held
            .iter()
            .filter(|(i, _)| **i != index)
            .flat_map(|(_, e)| e.iter().copied())
            .collect()
    }

    /// Press a set of entries for a control; keys already held by other controls are not pressed
    /// again.
    pub fn press(
        &mut self,
        injector: &mut dyn Injector,
        index: u8,
        entries: &[KeyEntry],
    ) -> Result<(), Error> {
        if self.held.contains_key(&index) {
            return Ok(());
        }
        let mut unique: Vec<KeyEntry> = Vec::new();
        // Only 0 on the keyboard page is "no action"; 0 on the mouse page is the left button.
        for entry in entries.iter().filter(|e| e.kind != 0x02 || e.code != 0) {
            if !unique.contains(entry) {
                unique.push(*entry);
            }
        }
        let others = self.others(index);
        let fresh: Vec<KeyEntry> = unique
            .iter()
            .copied()
            .filter(|e| !others.contains(e))
            .collect();
        // Even if the injector fails after a partial commit, keep ownership and send the up events;
        // keys already pressed must not be lost.
        self.held.insert(index, unique);
        match injector.press(&fresh) {
            Ok(()) => {
                self.events += 1;
                Ok(())
            }
            Err(e) => {
                let _ = self.release(injector, index);
                Err(e)
            }
        }
    }

    /// Release the entries a control holds; keys still held by other controls stay pressed.
    pub fn release(&mut self, injector: &mut dyn Injector, index: u8) -> Result<(), Error> {
        let Some(entries) = self.held.get(&index).cloned() else {
            return Ok(());
        };
        let others = self.others(index);
        let fresh: Vec<KeyEntry> = entries
            .iter()
            .copied()
            .filter(|e| !others.contains(e))
            .collect();
        if let Err(e) = injector.release(&fresh) {
            if !self.pending_release.contains(&index) {
                self.pending_release.push(index);
            }
            return Err(e);
        }
        self.pending_release.retain(|i| *i != index);
        self.held.remove(&index);
        self.events += 1;
        Ok(())
    }

    fn retry_releases(&mut self, injector: &mut dyn Injector, applied: &mut Applied) {
        for index in self.pending_release.clone() {
            if let Err(e) = self.release(injector, index) {
                applied.failures.push((index, e));
            }
        }
    }

    /// Release everything (on quit, disconnect or config change), from the highest index to the
    /// lowest.
    pub fn release_all(&mut self, injector: &mut dyn Injector) -> Vec<(u8, Error)> {
        let mut failures = Vec::new();
        for index in self.held.keys().copied().rev().collect::<Vec<_>>() {
            if let Err(e) = self.release(injector, index) {
                failures.push((index, e));
            }
        }
        failures
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::RecordingInjector;

    fn k(code: u8) -> KeyEntry {
        KeyEntry::new(code)
    }

    #[test]
    fn shared_keys_are_pressed_once_and_released_last() {
        let mut rec = RecordingInjector::default();
        let mut bridge = KeyBridge::new();
        bridge.press(&mut rec, 0, &[k(0xE3), k(0x04)]).unwrap();
        bridge.press(&mut rec, 1, &[k(0xE3), k(0x05)]).unwrap();
        assert_eq!(
            rec.keys
                .iter()
                .map(|(e, d)| (e.code, *d))
                .collect::<Vec<_>>(),
            vec![(0xE3, true), (0x04, true), (0x05, true)]
        );
        rec.keys.clear();
        bridge.release(&mut rec, 0).unwrap();
        assert_eq!(
            rec.keys
                .iter()
                .map(|(e, d)| (e.code, *d))
                .collect::<Vec<_>>(),
            vec![(0x04, false)]
        );
        rec.keys.clear();
        bridge.release(&mut rec, 1).unwrap();
        assert_eq!(
            rec.keys
                .iter()
                .map(|(e, d)| (e.code, *d))
                .collect::<Vec<_>>(),
            vec![(0x05, false), (0xE3, false)]
        );
        assert!(!bridge.is_holding());
        assert_eq!(bridge.events, 4);
    }

    #[test]
    fn apply_routes_execute_and_ignores_no_action_zero_codes() {
        let mut rec = RecordingInjector::default();
        let mut bridge = KeyBridge::new();
        let applied = bridge.apply(
            &mut rec,
            vec![
                Transition::Begin {
                    index: 2,
                    entries: vec![k(0)],
                },
                Transition::Execute {
                    index: 3,
                    action: HostAction::MomentaryLayer(1),
                },
                Transition::End { index: 2 },
                Transition::End { index: 5 },
            ],
        );
        assert!(rec.keys.is_empty());
        assert_eq!(applied.execute.len(), 1);
        assert!(applied.failures.is_empty());
        assert!(bridge.release_all(&mut rec).is_empty());
    }

    #[test]
    fn left_mouse_button_code_zero_is_pressed_and_released() {
        let left = KeyEntry::mouse(lackey_proto::MouseCode::Button(
            lackey_proto::MouseButton::Left,
        ));
        assert_eq!((left.kind, left.code), (0x07, 0));
        let mut rec = RecordingInjector::default();
        let mut bridge = KeyBridge::new();
        // A keyboard-page 0 mixed in is still ignored.
        bridge.press(&mut rec, 0, &[k(0), left]).unwrap();
        assert_eq!(rec.keys, vec![(left, true)]);
        bridge.release(&mut rec, 0).unwrap();
        assert_eq!(rec.keys, vec![(left, true), (left, false)]);
        assert!(!bridge.is_holding());
    }

    /// A router where controls 0 and 1 both have their press set to toggle hold Space.
    fn space_toggle_router() -> lackey_host::GestureRouter {
        let mut map = lackey_host::HostKeymap::default_keymap();
        for control in &mut map.controls[..2] {
            control.press = vec![k(0x2C)];
            control.press_behavior = lackey_host::LongPressBehavior::Toggle;
        }
        let mut router = lackey_host::GestureRouter::new();
        router.configure(Some(map));
        router
    }

    #[test]
    fn toggles_sharing_a_key_release_it_only_when_both_are_off() {
        use lackey_host::gesture::event;
        let mut router = space_toggle_router();
        let mut rec = RecordingInjector::default();
        let mut bridge = KeyBridge::new();
        let mut now = 0.0;
        let mut click = |bridge: &mut KeyBridge, rec: &mut RecordingInjector, index| {
            for pressed in [true, false] {
                now += 0.1;
                let applied = bridge.apply(rec, router.receive(event(index, pressed), now));
                assert!(applied.failures.is_empty());
            }
        };
        click(&mut bridge, &mut rec, 0);
        click(&mut bridge, &mut rec, 1);
        assert_eq!(rec.keys, vec![(k(0x2C), true)]);
        click(&mut bridge, &mut rec, 0);
        assert_eq!(rec.keys, vec![(k(0x2C), true)]);
        assert!(bridge.is_holding());
        click(&mut bridge, &mut rec, 1);
        assert_eq!(rec.keys, vec![(k(0x2C), true), (k(0x2C), false)]);
        assert!(!bridge.is_holding());
    }

    /// Records the press before returning an error, simulating an injector that committed only part
    /// of it.
    #[derive(Default)]
    struct FailingPress(RecordingInjector);

    impl Injector for FailingPress {
        fn press(&mut self, entries: &[KeyEntry]) -> Result<(), Error> {
            self.0.press(entries)?;
            Err(Error::Unsupported("test"))
        }
        fn release(&mut self, entries: &[KeyEntry]) -> Result<(), Error> {
            self.0.release(entries)
        }
        fn mouse_button(&mut self, _: crate::MouseButton, _: bool) -> Result<(), Error> {
            Ok(())
        }
        fn wheel(&mut self, _: i32, _: i32) -> Result<(), Error> {
            Ok(())
        }
        fn pointer_move(&mut self, _: i32, _: i32) -> Result<(), Error> {
            Ok(())
        }
    }

    #[test]
    fn failed_toggle_press_is_released_and_leaves_no_latch() {
        use lackey_host::gesture::event;
        let mut router = space_toggle_router();
        let mut bridge = KeyBridge::new();
        let mut failing = FailingPress::default();
        let applied = bridge.apply(&mut failing, router.receive(event(0, true), 0.0));
        assert_eq!(applied.failures.len(), 1);
        router.cancel_index(applied.failures[0].0);
        assert_eq!(failing.0.keys, vec![(k(0x2C), true), (k(0x2C), false)]);
        assert!(!bridge.is_holding());
        // No lock left behind: pressing again after release starts a new hold instead of ending
        // one.
        let mut rec = RecordingInjector::default();
        bridge.apply(&mut rec, router.receive(event(0, false), 0.1));
        bridge.apply(&mut rec, router.receive(event(0, true), 0.2));
        assert_eq!(rec.keys, vec![(k(0x2C), true)]);
    }
}
