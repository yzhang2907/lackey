//! Injecting gesture output, running actions and releasing held input.

use std::time::Instant;

use lackey_host::runner::KEYBOARD_OWNER;
use lackey_host::{HostAction, KeyEntry, MacroKeys, Transition};
use lackey_i18n::tr;
use lackey_input::{Injector, KeyBridge};
use lackey_proto::Control;

use super::Worker;
use crate::snapshot::clear_error_if;
use crate::Event;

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

impl Worker {
    /// If the injector failed to open earlier, try again (for example, the user has just granted
    /// the Accessibility permission); on success it replaces the recorder.
    pub(super) fn retry_injector(&mut self) {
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

    pub(super) fn apply(&mut self, transitions: Vec<Transition>) {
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
                            "{name}：移动指针失败：{e}",
                            "{name}: moving the pointer failed: {e}",
                            "{name}：ポインターを移動できませんでした：{e}"
                        ));
                    }
                }
                HostAction::Scroll(delta) => {
                    // One knob notch injects N wheel notches at once instead of going through the
                    // burst queue, so fast turning does not build up a backlog.
                    if let Err(e) = injector.wheel(-delta.dy, delta.dx) {
                        errors.push(tr!(
                            "{name}：滚动失败：{e}",
                            "{name}: scrolling failed: {e}",
                            "{name}：スクロールできませんでした：{e}"
                        ));
                    }
                }
                other => {
                    if let Some(runner) = self.runner.as_mut() {
                        if let Err(e) = runner.enqueue(index, other) {
                            errors.push(tr!(
                                "{name}：动作执行失败：{e}",
                                "{name}: the action could not start: {e}",
                                "{name}：動作を実行できませんでした：{e}"
                            ));
                        }
                    }
                }
            }
        }
        self.injector = Some(injector);
        let failed = !applied.failures.is_empty();
        for (index, e) in applied.failures {
            let name = Control::name_of(index);
            errors.push(tr!(
                "{name}：发送按键失败：{e}",
                "{name}: sending input failed: {e}",
                "{name}：入力を送信できませんでした：{e}"
            ));
            self.router.cancel_index(index);
        }
        if failed {
            // Canceling a control can end its layer or its toggle hold.
            self.refresh_layers();
        }
        for text in errors {
            self.fail(text);
        }
        for id in halos {
            self.open_halo(&id);
        }
    }

    pub(super) fn pump_runner(&mut self, now: f64) {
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
                "動作を実行できませんでした：{e}"
            );
            self.update(|s| s.last_error = Some(text.clone()));
            (self.on_event)(Event::Error(text));
        }
    }

    /// Repeat the held key, on platforms where the injector has to do it.
    pub(super) fn pump_repeat(&mut self) {
        let Some(injector) = self.injector.as_mut() else {
            return;
        };
        if let Err(e) = injector.repeat(Instant::now()) {
            self.fail(tr!(
                "按住的键没能连续输入：{e}",
                "Could not repeat the held key: {e}",
                "キーリピートを送信できませんでした：{e}"
            ));
        }
    }

    /// Release and forget all input state: close the halo, cancel actions and gestures, release all
    /// held keys. For `quarantine` see [`GestureRouter::cancel`]: use `true` while the link is up,
    /// so controls still held must be released first; use `false` on disconnect or offline, when
    /// the release event may already be lost and waiting for it would swallow the next press.
    ///
    /// [`GestureRouter::cancel`]: lackey_host::GestureRouter::cancel
    pub(super) fn release_all_input(&mut self, quarantine: bool) {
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
                    "{name}：松开按键失败：{e}",
                    "{name}: releasing the key failed: {e}",
                    "{name}：キーを離せませんでした：{e}"
                ));
            }
        }
        // Releasing an MO produces no transitions, so apply does not refresh the active layers.
        self.refresh_layers();
    }
}
