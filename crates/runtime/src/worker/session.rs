//! One connection to the receiver: commands, heartbeat, incoming frames, idling.

use std::sync::mpsc::TryRecvError;
use std::time::{Duration, Instant};

use lackey_hid::{InputWatch, Transport};
use lackey_host::HostKeymap;
use lackey_i18n::tr;
use lackey_proto::frame::Plaintext;
use lackey_proto::{settings, status, Battery, VendorKeyEvent};

use super::{Flow, Worker};
use crate::device::{
    plan_layer_lighting, query_info, query_power, read_keymap, read_keys, set_lighting,
    set_noise_reduction, write_bool_setting, write_lighting, write_u32_setting,
};
use crate::lighting::Step;
use crate::retry::PendingKeymap;
use crate::{
    Command, Event, ECHO_TIMEOUT, HEARTBEAT_INTERVAL, ONLINE_RECHECK, ONLINE_RECHECK_HOLDING,
    PUMP_TIMEOUT, REPLY_TIMEOUT,
};

/// Time until the next online recheck. If the last query failed, keep the long interval: a timeout
/// blocks the device thread for [`REPLY_TIMEOUT`], which must not happen every 2 seconds.
pub(super) fn online_recheck_interval(holding: bool, last_failed: bool) -> Duration {
    if holding && !last_failed {
        ONLINE_RECHECK_HOLDING
    } else {
        ONLINE_RECHECK
    }
}

impl Worker {
    pub(super) fn session(
        &mut self,
        transport: &mut Transport,
        mut watch: Option<InputWatch>,
    ) -> Flow {
        // The key unit may be in standby, so failing to read the keymap is not a failure: take
        // control with the default table first and read it once the unit wakes up.
        if self.config.keymap.is_none() && self.snapshot().keymap.is_none() {
            match read_keymap(transport) {
                Ok(map) => self.set_keymap(map),
                Err(e) => {
                    let error = tr!(
                        "读不到设备里保存的按键，设备可能在休眠。先用默认键位：{e}",
                        "Could not read the keys stored on the device, which may be asleep. Lackey uses the default keymap for now: {e}",
                        "デバイスに保存されたキーを読み取れませんでした。デバイスがスリープ中の可能性があります。ひとまず既定のキーマップを使用します：{e}"
                    );
                    self.fail(error.clone());
                    self.set_keymap(HostKeymap::default_keymap());
                    self.keymap_pending = Some(PendingKeymap::new(error, Instant::now()));
                }
            }
        } else if let Some(map) = self.snapshot().keymap {
            let _ = self.router.configure(Some(map));
            if let Some(pending) = self.keymap_pending.as_mut() {
                pending.reset(Instant::now());
            }
        }
        if let Err(e) = transport
            .set_software_online(true)
            .and_then(|()| transport.heartbeat())
        {
            self.fail(tr!(
                "连不上设备：{e}",
                "Could not connect to the device: {e}",
                "デバイスに接続できませんでした：{e}"
            ));
            return Flow::Reconnect;
        }
        let mut last_heartbeat = Instant::now();
        let mut last_echo = Instant::now();
        self.update(|s| {
            s.connected = true;
            s.heartbeats += 1;
        });
        (self.on_event)(Event::Connected);
        // The state of the device's lights is unknown after a reconnect: forget the last write so
        // the Layer 0 backlight is written again.
        self.lighting.forget();
        self.refresh_layers();
        let mut online_check_failed = !self.check_online(transport);
        let mut last_online_check = Instant::now();
        self.last_activity = Instant::now();
        self.paused = false;
        loop {
            match self.commands.try_recv() {
                Ok(Command::Stop) => return Flow::Stop,
                Ok(Command::SetKeymap(map)) => self.set_user_keymap(map),
                Ok(Command::ReadKeys(reply)) => {
                    let _ = reply.send(read_keys(transport).map_err(|e| e.to_string()));
                    self.drain_stray();
                }
                Ok(Command::WriteKey(index, entries, reply)) => {
                    let _ = reply.send(
                        transport
                            .write_key(index, &entries, REPLY_TIMEOUT)
                            .map_err(|e| e.to_string()),
                    );
                    self.drain_stray();
                }
                Ok(Command::QueryBattery(reply)) => {
                    let result = transport
                        .query_battery(REPLY_TIMEOUT)
                        .map_err(|e| e.to_string());
                    if let Ok(b) = &result {
                        self.update(|s| s.battery = Some(*b));
                        (self.on_event)(Event::Battery(*b));
                    }
                    let _ = reply.send(result);
                    self.drain_stray();
                }
                Ok(Command::QueryInfo(reply)) => {
                    let _ = reply.send(query_info(transport));
                    self.drain_stray();
                }
                Ok(Command::SetLighting(desired, reply)) => {
                    let _ = reply.send(set_lighting(transport, &desired));
                    // The Lights page changed the device record directly (including the master
                    // switch): invalidate the cache and recompute for the current layer at once, so
                    // that switching back to "working" restores the per-layer backlight immediately
                    // instead of at the next key press.
                    self.lighting.forget();
                    self.refresh_layers();
                    self.drain_stray();
                }
                Ok(Command::SetIdleTimeout(timeout)) => {
                    self.idle_timeout = timeout;
                    self.last_activity = Instant::now();
                }
                Ok(Command::SetHaloTimeout(t)) => self.halo_timeout = t,
                Ok(Command::QueryPower(reply)) => {
                    let _ = reply.send(query_power(transport));
                    self.drain_stray();
                }
                Ok(Command::SetSleepDelay(seconds, reply)) => {
                    let _ = reply.send(write_u32_setting(
                        transport,
                        settings::sleep_delay_write(seconds),
                        &settings::SLEEP_DELAY_REQUEST,
                        settings::is_sleep_delay_reply,
                        seconds,
                    ));
                    self.drain_stray();
                }
                Ok(Command::SetStandbyDelay(seconds, reply)) => {
                    let _ = reply.send(write_u32_setting(
                        transport,
                        settings::standby_delay_write(seconds),
                        &settings::STANDBY_DELAY_REQUEST,
                        settings::is_standby_delay_reply,
                        seconds,
                    ));
                    self.drain_stray();
                }
                Ok(Command::SetMicEnabled(enabled, reply)) => {
                    let _ = reply.send(write_bool_setting(
                        transport,
                        settings::mic_enable_write(enabled),
                        &settings::MIC_ENABLE_REQUEST,
                        settings::is_mic_enable_reply,
                        enabled,
                    ));
                    self.drain_stray();
                }
                Ok(Command::SetNoiseReduction(level, reply)) => {
                    let _ = reply.send(set_noise_reduction(transport, level));
                    self.drain_stray();
                }
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => return Flow::Stop,
            }
            if !self.paused && last_heartbeat.elapsed() >= HEARTBEAT_INTERVAL {
                if let Err(e) = transport.heartbeat() {
                    self.fail(tr!(
                        "接收器断开了，请拔下来重新插上：{e}",
                        "Lost contact with the receiver. Unplug it and plug it in again: {e}",
                        "レシーバーとの通信が切れました。挿し直してください：{e}"
                    ));
                    return Flow::Reconnect;
                }
                last_heartbeat = Instant::now();
                self.update(|s| s.heartbeats += 1);
            }
            // Requests of one backlight write follow each other without waiting for input.
            let wait = if self.lighting.busy() {
                Duration::ZERO
            } else {
                PUMP_TIMEOUT
            };
            match transport.recv(wait) {
                Ok(Some(frame)) => {
                    if self.handle_frame(&frame) {
                        last_echo = Instant::now();
                    }
                }
                Ok(None) => {}
                Err(e) => {
                    if !e.to_string().contains("Interrupted") {
                        self.fail(tr!(
                            "接收器断开了，请拔下来重新插上：{e}",
                            "Lost contact with the receiver. Unplug it and plug it in again: {e}",
                            "レシーバーとの通信が切れました。挿し直してください：{e}"
                        ));
                        return Flow::Reconnect;
                    }
                }
            }
            let now = self.now();
            let layers_before = self.router.active_layers();
            let transitions = self.router.advance(now);
            // A long-press MO reaching its threshold and knob turning on an OSL coming to a stop
            // only change the active layers and produce no transitions, so apply does not refresh
            // them.
            let layers_changed = self.router.active_layers() != layers_before;
            self.apply(transitions);
            if layers_changed {
                self.refresh_layers();
            }
            self.expire_turn(Instant::now());
            self.pump_runner(now);
            self.pump_repeat();
            self.pump_lighting(transport);
            if self
                .halo
                .as_ref()
                .is_some_and(|h| h.last_input.elapsed() > self.halo_timeout)
            {
                self.close_halo();
            }
            // The wireless link may not be back yet when the receiver has just been plugged in, and
            // the first query answers "offline"; recheck periodically.
            if last_online_check.elapsed()
                >= online_recheck_interval(self.bridge.is_holding(), online_check_failed)
            {
                online_check_failed = !self.check_online(transport);
                last_online_check = Instant::now();
            }
            // Read the device keymap late, once the key unit wakes up (only if it could not be read
            // at startup and the user gave no config).
            if self.keymap_read_due(Instant::now()) {
                let result = read_keymap(transport).map_err(|e| e.to_string());
                self.drain_stray();
                self.late_keymap(result, Instant::now());
            }
            if self.paused {
                // While paused, only listen passively on the standard HID interface; take control
                // again on device activity.
                let activity = watch
                    .as_mut()
                    .map_or(Ok(false), |w| w.saw_activity(Duration::ZERO));
                match activity {
                    Ok(true) => {
                        if let Err(e) = transport
                            .set_software_online(true)
                            .and_then(|()| transport.heartbeat())
                        {
                            self.fail(tr!(
                                "无法唤醒设备：{e}",
                                "Could not wake the device: {e}",
                                "デバイスを復帰できませんでした：{e}"
                            ));
                            return Flow::Reconnect;
                        }
                        last_heartbeat = Instant::now();
                        last_echo = Instant::now();
                        self.last_activity = Instant::now();
                        self.paused = false;
                        self.update(|s| {
                            s.paused = false;
                            s.heartbeats += 1;
                        });
                        (self.on_event)(Event::Resumed);
                    }
                    Ok(false) => {}
                    Err(e) => {
                        self.fail(tr!(
                            "Lackey 没法知道设备有没有被唤醒。请把接收器拔下来重新插上：{e}",
                            "Lackey cannot tell when you wake the device. Unplug the receiver and plug it in again: {e}",
                            "デバイスの復帰を検知できません。レシーバーを挿し直してください：{e}"
                        ));
                        watch = None;
                    }
                }
                continue;
            }
            if let Some(timeout) = self.idle_timeout {
                if self.last_activity.elapsed() >= timeout
                    && !self.bridge.is_holding()
                    && watch.is_some()
                {
                    self.release_all_input(false);
                    if let Err(e) = transport.set_software_online(false) {
                        self.fail(tr!(
                            "设备没能进入待机：{e}",
                            "The device could not go idle: {e}",
                            "デバイスをアイドルにできませんでした：{e}"
                        ));
                    }
                    self.paused = true;
                    self.update(|s| s.paused = true);
                    (self.on_event)(Event::Paused);
                    continue;
                }
            }
            if last_echo.elapsed() > ECHO_TIMEOUT {
                self.fail(tr!(
                    "接收器断开了，请拔下来重新插上。",
                    "Lost contact with the receiver. Unplug it and plug it in again.",
                    "レシーバーとの通信が切れました。挿し直してください。"
                ));
                return Flow::Reconnect;
            }
        }
    }

    /// Send the next request of a backlight write that is due. The rest waits for the next round of
    /// the loop, so that keys and knob notches are handled in between.
    fn pump_lighting(&mut self, transport: &mut Transport) {
        let now = Instant::now();
        if self.paused || self.snapshot().online == Some(false) {
            self.lighting.interrupt(now);
            return;
        }
        let result = match self.lighting.step(now) {
            None => return,
            Some(Step::Plan(target)) => {
                plan_layer_lighting(transport, &target).map(|writes| self.lighting.planned(writes))
            }
            Some(Step::Write(frame)) => {
                write_lighting(transport, &frame).map(|()| self.lighting.acknowledged())
            }
        };
        if let Err(e) = result {
            if self.lighting.failed(Instant::now()) {
                self.fail(tr!(
                    "无法更改灯光：{e}",
                    "Could not change the lights: {e}",
                    "ライトを変更できませんでした：{e}"
                ));
            }
        }
        self.drain_stray();
    }

    /// Query once whether the key unit is online; returns whether the query succeeded. Errors and
    /// timeouts are only reported, not treated as offline.
    fn check_online(&mut self, transport: &mut Transport) -> bool {
        let result = transport.query_online(REPLY_TIMEOUT);
        // Frames received while waiting for the reply all precede it, so handle them first:
        // otherwise a key pressed just now would be ordered after "offline" and its release would
        // be missed.
        self.drain_stray();
        match result {
            Ok(online) => {
                self.set_online(online);
                true
            }
            Err(e) => {
                self.fail(tr!(
                    "查不到设备有没有开机：{e}",
                    "Could not check whether the device is on: {e}",
                    "デバイスの電源が入っているか確認できませんでした：{e}"
                ));
                false
            }
        }
    }

    /// Record the answer to an online query. One "offline" is enough: it is a status byte the
    /// receiver answered explicitly, not a timeout. A false alarm merely releases held keys, while
    /// a miss leaves a key held down.
    pub(super) fn set_online(&mut self, online: bool) {
        let before = self.snapshot().online;
        self.update(|s| s.online = Some(online));
        if online {
            if before != Some(true) {
                // The key unit has just come online: redo a backlight write that failed earlier.
                self.refresh_layers();
            }
        } else if before != Some(false) || self.bridge.is_holding() {
            // Do this only once, when the unit really drops off; if it is already recorded as
            // offline but keys are still held (for example, the last release failed), release them
            // too.
            self.release_all_input(false);
        }
    }

    fn drain_stray(&mut self) {
        while let Ok(frame) = self.stray.1.try_recv() {
            self.handle_frame(&frame);
        }
    }

    /// Handle one frame; returns whether it is a heartbeat echo.
    pub(super) fn handle_frame(&mut self, frame: &Plaintext) -> bool {
        if frame[..5] == status::HEARTBEAT {
            self.update(|s| s.echoes += 1);
            return true;
        }
        if let Some(event) = VendorKeyEvent::decode(frame) {
            // A key event from the key unit means it is certainly online and not idle.
            self.last_activity = Instant::now();
            self.update(|s| s.online = Some(true));
            self.retry_injector();
            let now = self.now();
            (self.on_event)(Event::Key(event, now));
            if event.pressed && event.control.is_rotation() {
                self.note_turn(Instant::now());
            }
            if self.intercept_for_halo(event) {
                return false;
            }
            let transitions = self.router.receive(event, now);
            self.apply(transitions);
            // Layer switches (MO press / release, TG / TO / OSL) produce no transitions themselves,
            // but the set of active layers has changed: refresh once more here.
            self.refresh_layers();
            return false;
        }
        if let Some((kind, value)) = settings::parse_state_notice(frame) {
            match kind {
                settings::NOTICE_STANDBY => self.update(|s| s.standby = Some(value == 1)),
                _ => {
                    self.update(|s| s.link = Some(value == 1));
                    if value == 0 {
                        // The key unit is disconnected while the receiver is still there: the
                        // release events will not come.
                        self.release_all_input(false);
                    }
                }
            }
            return false;
        }
        if status::is_battery_notice(frame) {
            self.update(|s| s.online = Some(true));
            if let Ok(b) = status::parse_battery_notice(frame) {
                let merged = Battery {
                    charging: self.snapshot().battery.and_then(|old| old.charging),
                    ..b
                };
                self.update(|s| s.battery = Some(merged));
                (self.on_event)(Event::Battery(merged));
            }
        }
        false
    }
}
