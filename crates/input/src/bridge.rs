//! 把手势状态机的 [`Transition`] 翻译成注入调用，并记住每个控件按住了什么。
//!
//! 与 olanzi 的 `VendorKeyBridge` 一致：同一个键被多个控件同时持有时，只在第一次按下
//! 时真正按下、最后一次松开时真正松开；某控件注入失败只取消该控件，补 up 会重试。

use std::collections::BTreeMap;

use halokey_host::{HostAction, KeyEntry, Transition};

use crate::{Error, Injector};

/// 一次 `apply` 的结果。
#[derive(Debug, Default)]
pub struct Applied {
    /// 需要由上层执行的非键盘动作（切换应用、宏）。
    pub execute: Vec<(u8, HostAction)>,
    /// 注入失败的控件与错误；状态机应对这些控件调用 `cancel_index`。
    pub failures: Vec<(u8, Error)>,
}

/// 键盘持有状态。
#[derive(Debug, Default)]
pub struct KeyBridge {
    held: BTreeMap<u8, Vec<KeyEntry>>,
    pending_release: Vec<u8>,
    /// 成功注入的边沿计数。
    pub events: u64,
}

impl KeyBridge {
    /// 新建。
    pub fn new() -> KeyBridge {
        KeyBridge::default()
    }

    /// 当前是否有控件持有键。
    pub fn is_holding(&self) -> bool {
        !self.held.is_empty()
    }

    /// 应用一批转换。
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

    /// 为控件按下一组条目；已被其他控件持有的键不再重复按下。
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
        // 只有键盘页的 0 是"无动作"；鼠标页的 0 是左键。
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
        // 即使注入器在部分提交后失败，也保留所有权并补 up，不能遗失已经按下的键。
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

    /// 松开控件持有的条目；仍被其他控件持有的键保持按下。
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

    /// 松开一切（退出、断开、配置切换时），从高 index 到低。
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
        let left = KeyEntry::mouse(halokey_proto::MouseCode::Button(1));
        assert_eq!((left.kind, left.code), (0x07, 0));
        let mut rec = RecordingInjector::default();
        let mut bridge = KeyBridge::new();
        // 键盘页的 0 混在一起时仍被忽略。
        bridge.press(&mut rec, 0, &[k(0), left]).unwrap();
        assert_eq!(rec.keys, vec![(left, true)]);
        bridge.release(&mut rec, 0).unwrap();
        assert_eq!(rec.keys, vec![(left, true), (left, false)]);
        assert!(!bridge.is_holding());
    }

    /// 控件 0、1 都把单击设成切换按住空格的路由器。
    fn space_toggle_router() -> halokey_host::GestureRouter {
        let mut map = halokey_host::HostKeymap::default_keymap();
        for control in &mut map.controls[..2] {
            control.press = vec![k(0x2C)];
            control.press_behavior = halokey_host::LongPressBehavior::Toggle;
        }
        let mut router = halokey_host::GestureRouter::new();
        router.configure(Some(map));
        router
    }

    #[test]
    fn toggles_sharing_a_key_release_it_only_when_both_are_off() {
        use halokey_host::gesture::event;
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

    /// 按下时先记录再报错，模拟只提交了一部分的注入器。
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
        use halokey_host::gesture::event;
        let mut router = space_toggle_router();
        let mut bridge = KeyBridge::new();
        let mut failing = FailingPress::default();
        let applied = bridge.apply(&mut failing, router.receive(event(0, true), 0.0));
        assert_eq!(applied.failures.len(), 1);
        router.cancel_index(applied.failures[0].0);
        assert_eq!(failing.0.keys, vec![(k(0x2C), true), (k(0x2C), false)]);
        assert!(!bridge.is_holding());
        // 没有残留的锁：松开后再按一次是重新按住，而不是解除。
        let mut rec = RecordingInjector::default();
        bridge.apply(&mut rec, router.receive(event(0, false), 0.1));
        bridge.apply(&mut rec, router.receive(event(0, true), 0.2));
        assert_eq!(rec.keys, vec![(k(0x2C), true)]);
    }
}
