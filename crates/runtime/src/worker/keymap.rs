//! Installing keymaps, the late read of the device keymap, and the active layers.

use std::time::Instant;

use lackey_host::HostKeymap;
use lackey_i18n::tr;

use super::Worker;
use crate::lighting::TURN_LINGER;
use crate::snapshot::{clear_error_if, keymap_installed};
use crate::Event;

impl Worker {
    pub(super) fn set_keymap(&mut self, map: HostKeymap) {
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
    pub(super) fn set_user_keymap(&mut self, map: HostKeymap) {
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
    pub(super) fn keymap_read_due(&self, now: Instant) -> bool {
        self.keymap_pending
            .as_ref()
            .is_some_and(|p| now >= p.next_attempt)
            && self.snapshot().online == Some(true)
    }

    /// Handle the result of one late read.
    pub(super) fn late_keymap(&mut self, result: Result<HostKeymap, String>, now: Instant) {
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

    /// The knob has moved by one notch. An open halo menu takes the notch, but the lights show it.
    pub(super) fn note_turn(&mut self, now: Instant) {
        self.last_turn = Some(now);
        self.refresh_layers();
    }

    /// Turn the lights triggered by turning off once the knob has stopped.
    pub(super) fn expire_turn(&mut self, now: Instant) {
        if self
            .last_turn
            .is_some_and(|t| now.duration_since(t) >= TURN_LINGER)
        {
            self.last_turn = None;
            self.refresh_layers();
        }
    }

    /// Refresh what follows from the state of the controls, that is, the active layers, the pressed
    /// controls, the toggle holds and a turning knob: snapshot, event, backlight scheduling.
    pub(super) fn refresh_layers(&mut self) {
        let layers = self.router.active_layers();
        let snapshot = self.snapshot();
        let changed = snapshot.active_layers != layers;
        let record = snapshot
            .keymap
            .as_ref()
            .and_then(|m| m.effective_lighting(&layers))
            .copied();
        let desired = record.map(|lighting| {
            let pressed: Vec<u8> = self.router.pressed().collect();
            let toggle_held: Vec<u8> = self.router.toggle_held().collect();
            lighting.resolve(&pressed, &toggle_held, self.last_turn.is_some())
        });
        self.lighting.note(desired, record, Instant::now());
        self.update(|s| {
            s.active_layers = layers.clone();
            s.effective_lighting = desired;
        });
        if changed {
            (self.on_event)(Event::Layers(layers));
        }
    }
}
