//! Device queries and settings I/O over an open transport.

use std::time::Duration;

use lackey_hid::Transport;
use lackey_host::{HostKeymap, KeyEntry, LayerLighting};
use lackey_i18n::tr;
use lackey_proto::settings::NoiseReductionSetting;
use lackey_proto::{settings, Control, KeyConfigReply, Lighting};

use crate::lighting::layer_backlight_allowed;
use crate::{DeviceInfo, PowerInfo, REPLY_TIMEOUT};

pub(crate) fn read_keys(
    transport: &mut Transport,
) -> Result<Vec<KeyConfigReply>, lackey_hid::Error> {
    Control::ALL
        .iter()
        .map(|c| transport.read_key(c.index(), REPLY_TIMEOUT))
        .collect()
}

/// Read the device's six-slot table and generate a base host mapping.
pub fn read_keymap(transport: &mut Transport) -> Result<HostKeymap, Box<dyn std::error::Error>> {
    let replies = read_keys(transport)?;
    let bindings: Vec<(u8, Vec<KeyEntry>)> = replies
        .iter()
        .map(|r| {
            (
                r.index,
                r.entries
                    .iter()
                    .map(|e| KeyEntry {
                        kind: e.kind.byte(),
                        code: e.code,
                    })
                    .collect(),
            )
        })
        .collect();
    Ok(HostKeymap::from_device_bindings(&bindings)?)
}

pub(crate) fn query_info(transport: &mut Transport) -> DeviceInfo {
    let mut info = DeviceInfo::default();
    match transport.transact(&settings::DONGLE_VERSION_REQUEST, REPLY_TIMEOUT, |f| {
        settings::is_dongle_version_reply(f)
    }) {
        Ok(f) => match settings::parse_version(&f) {
            Ok(v) => info.dongle_firmware = Some(v.to_string()),
            Err(e) => info.errors.push(tr!(
                "接收器版本：{e}",
                "Receiver version: {e}",
                "レシーバーのバージョン：{e}"
            )),
        },
        Err(e) => info.errors.push(tr!(
            "接收器版本：{e}",
            "Receiver version: {e}",
            "レシーバーのバージョン：{e}"
        )),
    }
    match transport.transact(&settings::FIRMWARE_VERSION_REQUEST, REPLY_TIMEOUT, |f| {
        settings::is_firmware_version_reply(f)
    }) {
        Ok(f) => match settings::parse_version(&f) {
            Ok(v) => info.firmware = Some(v.to_string()),
            Err(e) => info.errors.push(tr!(
                "本体版本：{e}",
                "Key unit version: {e}",
                "本体のバージョン：{e}"
            )),
        },
        Err(e) => info.errors.push(tr!(
            "本体版本：{e}",
            "Key unit version: {e}",
            "本体のバージョン：{e}"
        )),
    }
    match transport.transact(&settings::NOISE_REDUCTION_REQUEST, REPLY_TIMEOUT, |f| {
        settings::is_noise_reduction_reply(f)
    }) {
        Ok(f) => match settings::parse_noise_reduction(&f) {
            Ok(n) => info.noise_reduction = Some(n.raw),
            Err(e) => info.errors.push(noise_reduction_error(e)),
        },
        Err(e) => info.errors.push(noise_reduction_error(e)),
    }
    match read_lighting(transport) {
        Ok(l) => info.lighting = Some(l),
        Err(e) => info
            .errors
            .push(tr!("灯光：{e}", "Lights: {e}", "ライト：{e}")),
    }
    info
}

fn read_lighting(transport: &mut Transport) -> Result<Lighting, String> {
    let frame = transport
        .transact(&settings::LIGHTING_REQUEST, REPLY_TIMEOUT, |f| {
            settings::is_lighting_reply(f)
        })
        .map_err(|e| e.to_string())?;
    settings::parse_lighting(&frame).map_err(|e| e.to_string())
}

/// Write a layer's backlight on top of the device's current values: change only the kind and
/// brightness of the four lights, waiting for an acknowledgement of each write (no read-back
/// verification, saving two round trips).
pub(crate) fn write_layer_lighting(
    transport: &mut Transport,
    desired: &LayerLighting,
) -> Result<(), String> {
    let current = read_lighting(transport)?;
    // The global mode is not "working": the user chose all off / all on in the settings page, so
    // the per-layer backlight gives way and writes nothing.
    if !layer_backlight_allowed(current.mode) {
        return Ok(());
    }
    let target = desired.device_lighting(&current);
    let mut writes = settings::lighting_writes(&target, &current).map_err(|e| e.to_string())?;
    // The firmware only (re)starts the lights written this time, and lights not written are
    // interrupted: for lights that are on, write the effect and work time again whether or not they
    // changed, so they all restart together.
    for (i, light) in target.lights.iter().enumerate() {
        if light.kind != 0 {
            writes.push(settings::lighting_write_frame(&target, 0x04, i as u8));
            writes.push(settings::lighting_write_frame(&target, 0x08, i as u8));
        }
    }
    if std::env::var_os("LACKEY_DEBUG").is_some() {
        eprintln!("[lackey] backlight: current {current:?}\n[lackey] backlight: target {target:?}\n[lackey] backlight: {} writes", writes.len());
    }
    for request in &writes {
        transport
            .transact(request, REPLY_TIMEOUT, |f| {
                settings::matches_lighting_write_reply(f, request)
            })
            .map_err(|e| {
                tr!(
                    "灯光写入未确认：{e}",
                    "Light write was not acknowledged: {e}",
                    "ライトの書き込みが確認されませんでした：{e}"
                )
            })?;
    }
    Ok(())
}

/// Read back the current values first, write only the fields that differ, wait for each
/// acknowledgement, and finally verify by reading back.
pub(crate) fn set_lighting(
    transport: &mut Transport,
    desired: &Lighting,
) -> Result<Lighting, String> {
    let current = read_lighting(transport)?;
    let writes = settings::lighting_writes(desired, &current).map_err(|e| e.to_string())?;
    for request in &writes {
        transport
            .transact(request, REPLY_TIMEOUT, |f| {
                settings::matches_lighting_write_reply(f, request)
            })
            .map_err(|e| {
                tr!(
                    "灯光写入未确认：{e}",
                    "Light write was not acknowledged: {e}",
                    "ライトの書き込みが確認されませんでした：{e}"
                )
            })?;
    }
    let after = read_lighting(transport)?;
    if &after != desired {
        return Err(tr!(
            "灯光写入后读回与期望不一致",
            "Lights read back differently from what was written",
            "ライトの読み戻しが書き込んだ値と一致しません"
        ));
    }
    Ok(after)
}

fn read_u32(
    transport: &mut Transport,
    request: &[u8],
    matches: fn(&[u8]) -> bool,
) -> Result<u32, String> {
    let frame = transport
        .transact(request, REPLY_TIMEOUT, |f| matches(f))
        .map_err(|e| e.to_string())?;
    settings::parse_u32_reply(&frame).map_err(|e| e.to_string())
}

fn read_bool(
    transport: &mut Transport,
    request: &[u8],
    matches: fn(&[u8]) -> bool,
) -> Result<bool, String> {
    let frame = transport
        .transact(request, REPLY_TIMEOUT, |f| matches(f))
        .map_err(|e| e.to_string())?;
    settings::parse_bool_reply(&frame).map_err(|e| e.to_string())
}

/// Read the power and microphone settings; each item fails independently.
pub(crate) fn query_power(transport: &mut Transport) -> PowerInfo {
    let mut info = PowerInfo::default();
    match read_bool(
        transport,
        &settings::STANDBY_STATE_REQUEST,
        settings::is_standby_state_reply,
    ) {
        Ok(v) => info.standby = Some(v),
        Err(e) => info.errors.push(tr!(
            "待机状态：{e}",
            "Standby state: {e}",
            "スタンバイ状態：{e}"
        )),
    }
    match read_u32(
        transport,
        &settings::STANDBY_DELAY_REQUEST,
        settings::is_standby_delay_reply,
    ) {
        Ok(v) => info.standby_delay = Some(v),
        Err(e) => info.errors.push(tr!(
            "待机时间：{e}",
            "Standby delay: {e}",
            "スタンバイまで：{e}"
        )),
    }
    match read_u32(
        transport,
        &settings::SLEEP_DELAY_REQUEST,
        settings::is_sleep_delay_reply,
    ) {
        Ok(v) => info.sleep_delay = Some(v),
        Err(e) => info.errors.push(tr!(
            "休眠延时：{e}",
            "Sleep delay: {e}",
            "スリープまで：{e}"
        )),
    }
    match read_bool(
        transport,
        &settings::MIC_ENABLE_REQUEST,
        settings::is_mic_enable_reply,
    ) {
        Ok(v) => info.mic_enabled = Some(v),
        Err(e) => info.errors.push(tr!(
            "麦克风开关：{e}",
            "Microphone switch: {e}",
            "マイクのオン/オフ：{e}"
        )),
    }
    match transport.transact(&settings::NOISE_REDUCTION_REQUEST, REPLY_TIMEOUT, |f| {
        settings::is_noise_reduction_reply(f)
    }) {
        Ok(f) => match settings::parse_noise_reduction_setting(&f) {
            Ok(v) => info.noise_reduction = Some(v),
            Err(e) => info.errors.push(noise_reduction_error(e)),
        },
        Err(e) => info.errors.push(noise_reduction_error(e)),
    }
    info
}

/// After writing, do not wait for an acknowledgement frame (format unknown); verify directly by
/// reading back.
pub(crate) fn write_u32_setting(
    transport: &mut Transport,
    request: [u8; 8],
    read_request: &[u8],
    matches: fn(&[u8]) -> bool,
    expected: u32,
) -> Result<u32, String> {
    transport.send(&request).map_err(|e| e.to_string())?;
    std::thread::sleep(Duration::from_millis(150));
    let actual = read_u32(transport, read_request, matches)?;
    if actual != expected {
        return Err(tr!(
            "写入后读回为 {actual}，期望 {expected}",
            "Read back {actual} after writing, expected {expected}",
            "書き込み後の読み戻しが {actual} でした（期待値 {expected}）"
        ));
    }
    Ok(actual)
}

pub(crate) fn write_bool_setting(
    transport: &mut Transport,
    request: [u8; 5],
    read_request: &[u8],
    matches: fn(&[u8]) -> bool,
    expected: bool,
) -> Result<bool, String> {
    transport.send(&request).map_err(|e| e.to_string())?;
    std::thread::sleep(Duration::from_millis(150));
    let actual = read_bool(transport, read_request, matches)?;
    if actual != expected {
        return Err(tr!(
            "写入后读回为 {actual}，期望 {expected}",
            "Read back {actual} after writing, expected {expected}",
            "書き込み後の読み戻しが {actual} でした（期待値 {expected}）"
        ));
    }
    Ok(actual)
}

pub(crate) fn set_noise_reduction(
    transport: &mut Transport,
    level: u8,
) -> Result<NoiseReductionSetting, String> {
    if level > 1 {
        return Err(tr!(
            "降噪等级只能是 0 或 1",
            "Noise reduction level must be 0 or 1",
            "ノイズ低減のレベルは 0 か 1 です"
        ));
    }
    let (low, high) = settings::NOISE_REDUCTION_STUDIO_PARAMS;
    transport
        .send(&settings::noise_reduction_write(level, low, high))
        .map_err(|e| e.to_string())?;
    std::thread::sleep(Duration::from_millis(150));
    let frame = transport
        .transact(&settings::NOISE_REDUCTION_REQUEST, REPLY_TIMEOUT, |f| {
            settings::is_noise_reduction_reply(f)
        })
        .map_err(|e| e.to_string())?;
    let actual = settings::parse_noise_reduction_setting(&frame).map_err(|e| e.to_string())?;
    if actual.level != level {
        return Err(tr!(
            "写入后读回等级为 {}，期望 {level}",
            "Read back level {} after writing, expected {level}",
            "書き込み後の読み戻しレベルが {} でした（期待値 {level}）",
            actual.level
        ));
    }
    Ok(actual)
}

/// Error written to the device information when the noise reduction setting cannot be read.
fn noise_reduction_error(e: impl std::fmt::Display) -> String {
    tr!("降噪：{e}", "Noise reduction: {e}", "ノイズ低減：{e}")
}
