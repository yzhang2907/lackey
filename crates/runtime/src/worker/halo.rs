//! The halo menu: taking over the controls, opening, closing and running options.

use std::time::Instant;

use lackey_host::HostAction;
use lackey_i18n::tr;
use lackey_proto::{Control, VendorKeyEvent};

use super::{HaloState, Worker};
use crate::{Event, HALO_OWNER};

impl Worker {
    /// An open halo menu takes over the knob and keys; returns `true` when the event was consumed
    /// and must not go on to the gesture router.
    pub(super) fn intercept_for_halo(&mut self, event: VendorKeyEvent) -> bool {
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

    pub(super) fn open_halo(&mut self, id: &str) {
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

    pub(super) fn close_halo(&mut self) {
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
}
