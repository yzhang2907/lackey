//! Device queries and settings I/O over an open transport.

use std::time::Duration;

use lackey_hid::Transport;
use lackey_host::{HostKeymap, KeyEntry, LayerLighting};
use lackey_i18n::tr;
use lackey_proto::settings::NoiseReductionSetting;
use lackey_proto::{Control, KeyConfigReply, Lighting, NoiseReductionLevel, settings};

use crate::lighting::layer_backlight_allowed;
use crate::{DeviceInfo, Error, PowerInfo, REPLY_TIMEOUT};

pub(crate) fn read_keys(
    transport: &mut Transport,
) -> Result<Vec<KeyConfigReply>, lackey_hid::Error> {
    Control::ALL
        .iter()
        .map(|c| transport.read_key(c.index(), REPLY_TIMEOUT))
        .collect()
}

/// Read the device's six-slot table and generate a base host mapping.
pub fn read_keymap(transport: &mut Transport) -> Result<HostKeymap, Error> {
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
            Err(e) => info.errors.push(tr!("Receiver version: {e}")),
        },
        Err(e) => info.errors.push(tr!("Receiver version: {e}")),
    }
    match transport.transact(&settings::FIRMWARE_VERSION_REQUEST, REPLY_TIMEOUT, |f| {
        settings::is_firmware_version_reply(f)
    }) {
        Ok(f) => match settings::parse_version(&f) {
            Ok(v) => info.firmware = Some(v.to_string()),
            Err(e) => info.errors.push(tr!("Device version: {e}")),
        },
        Err(e) => info.errors.push(tr!("Device version: {e}")),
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
        Err(e) => info.errors.push(tr!("Lights: {e}")),
    }
    info
}

fn read_lighting(transport: &mut Transport) -> Result<Lighting, Error> {
    let frame = transport.transact(&settings::LIGHTING_REQUEST, REPLY_TIMEOUT, |f| {
        settings::is_lighting_reply(f)
    })?;
    Ok(settings::parse_lighting(&frame)?)
}

/// The writes that put a layer's backlight on top of the device's current values: only the kind and
/// brightness of the four lights change.
pub(crate) fn plan_layer_lighting(
    transport: &mut Transport,
    desired: &LayerLighting,
) -> Result<Vec<Vec<u8>>, Error> {
    let current = read_lighting(transport)?;
    // The global mode is not "working": the user chose all off / all on, so the
    // per-layer backlight gives way and writes nothing.
    if !layer_backlight_allowed(current.mode) {
        return Ok(Vec::new());
    }
    let target = desired.device_lighting(&current);
    let writes = layer_writes(&target, &current)?;
    log::debug!("backlight: current {current:?}");
    log::debug!("backlight: target {target:?}");
    log::debug!("backlight: {} writes", writes.len());
    Ok(writes)
}

/// The writes that change `current` into `target` and restart every light that is on.
///
/// The firmware only (re)starts the lights written this time, and lights not written are
/// interrupted, so a light that is on gets its effect and work time whether or not they changed.
/// A light starts when its effect arrives: the effects go out back to back, once per light, so that
/// breathing lights start as close together as possible.
fn layer_writes(target: &Lighting, current: &Lighting) -> Result<Vec<Vec<u8>>, Error> {
    const EFFECT: u8 = 0x04;
    const WORK_TIME: u8 = 0x08;
    let lit = |light: u8| target.lights[usize::from(light)].kind != 0;
    let mut writes = settings::lighting_writes(target, current)?;
    // Bytes 4 and 5 of a frame are the field and the light.
    writes.retain(|f| f[4] != EFFECT || !lit(f[5]));
    for field in [EFFECT, WORK_TIME] {
        for light in (0..target.lights.len() as u8).filter(|&i| lit(i)) {
            writes.push(settings::lighting_write_frame(target, field, light));
        }
    }
    Ok(writes)
}

/// Send one light write and wait for its acknowledgement; there is no read-back.
pub(crate) fn write_lighting(transport: &mut Transport, request: &[u8]) -> Result<(), Error> {
    transport
        .transact(request, REPLY_TIMEOUT, |f| {
            settings::matches_lighting_write_reply(f, request)
        })
        .map(|_| ())
        .map_err(Error::LightingUnconfirmed)
}

/// Read back the current values first, write only the fields that differ, wait for each
/// acknowledgement, and finally verify by reading back.
pub(crate) fn set_lighting(
    transport: &mut Transport,
    desired: &Lighting,
) -> Result<Lighting, Error> {
    let current = read_lighting(transport)?;
    let writes = settings::lighting_writes(desired, &current)?;
    for request in &writes {
        write_lighting(transport, request)?;
    }
    let after = read_lighting(transport)?;
    if &after != desired {
        return Err(Error::LightingNotApplied);
    }
    Ok(after)
}

fn read_u32(
    transport: &mut Transport,
    request: &[u8],
    matches: fn(&[u8]) -> bool,
) -> Result<u32, Error> {
    let frame = transport.transact(request, REPLY_TIMEOUT, |f| matches(f))?;
    Ok(settings::parse_u32_reply(&frame)?)
}

fn read_bool(
    transport: &mut Transport,
    request: &[u8],
    matches: fn(&[u8]) -> bool,
) -> Result<bool, Error> {
    let frame = transport.transact(request, REPLY_TIMEOUT, |f| matches(f))?;
    Ok(settings::parse_bool_reply(&frame)?)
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
        Err(e) => info.errors.push(tr!("Sleep state: {e}")),
    }
    match read_u32(
        transport,
        &settings::STANDBY_DELAY_REQUEST,
        settings::is_standby_delay_reply,
    ) {
        Ok(v) => info.standby_delay = Some(v),
        Err(e) => info.errors.push(tr!("Sleep time: {e}")),
    }
    match read_u32(
        transport,
        &settings::SLEEP_DELAY_REQUEST,
        settings::is_sleep_delay_reply,
    ) {
        Ok(v) => info.sleep_delay = Some(v),
        Err(e) => info.errors.push(tr!("Power-off time: {e}")),
    }
    match read_bool(
        transport,
        &settings::MIC_ENABLE_REQUEST,
        settings::is_mic_enable_reply,
    ) {
        Ok(v) => info.mic_enabled = Some(v),
        Err(e) => info.errors.push(tr!("Microphone switch: {e}")),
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
) -> Result<u32, Error> {
    transport.send(&request)?;
    std::thread::sleep(Duration::from_millis(150));
    let actual = read_u32(transport, read_request, matches)?;
    if actual != expected {
        return Err(Error::NotApplied {
            expected: expected.into(),
            actual: actual.into(),
        });
    }
    Ok(actual)
}

pub(crate) fn write_bool_setting(
    transport: &mut Transport,
    request: [u8; 5],
    read_request: &[u8],
    matches: fn(&[u8]) -> bool,
    expected: bool,
) -> Result<bool, Error> {
    transport.send(&request)?;
    std::thread::sleep(Duration::from_millis(150));
    let actual = read_bool(transport, read_request, matches)?;
    if actual != expected {
        return Err(Error::NotApplied {
            expected: expected.into(),
            actual: actual.into(),
        });
    }
    Ok(actual)
}

pub(crate) fn set_noise_reduction(
    transport: &mut Transport,
    level: NoiseReductionLevel,
) -> Result<NoiseReductionSetting, Error> {
    let (low, high) = settings::NOISE_REDUCTION_STUDIO_PARAMS;
    transport.send(&settings::noise_reduction_write(level, low, high))?;
    std::thread::sleep(Duration::from_millis(150));
    let frame = transport.transact(&settings::NOISE_REDUCTION_REQUEST, REPLY_TIMEOUT, |f| {
        settings::is_noise_reduction_reply(f)
    })?;
    let actual = settings::parse_noise_reduction_setting(&frame)?;
    if actual.level != level.number() {
        return Err(Error::NoiseReductionNotApplied {
            expected: level.number(),
            actual: actual.level,
        });
    }
    Ok(actual)
}

/// Error written to the device information when the noise reduction setting cannot be read.
fn noise_reduction_error(e: impl std::fmt::Display) -> String {
    tr!("Noise reduction: {e}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use lackey_proto::settings::IndicatorLight;

    /// The field and the light of each write.
    fn order(target: &Lighting, current: &Lighting) -> Vec<(u8, u8)> {
        let writes = layer_writes(target, current).unwrap();
        writes.iter().map(|f| (f[4], f[5])).collect()
    }

    fn lighting(kinds: [u8; 4], brightness: u8) -> Lighting {
        Lighting {
            mode: 2,
            brightness: 7,
            lights: kinds.map(|kind| IndicatorLight {
                kind,
                work_time: 255,
                breathe_level: 2,
                breathe_brightness: brightness,
                always_on_brightness: 4,
            }),
        }
    }

    #[test]
    fn effects_are_written_back_to_back_after_the_other_settings() {
        let current = lighting([1, 0, 1, 2], 4);
        let target = lighting([0, 2, 2, 2], 20);
        assert_eq!(
            order(&target, &current),
            [
                (0x20, 0),
                (0x04, 0), // goes dark
                (0x20, 1),
                (0x20, 2),
                (0x20, 3),
                (0x04, 1),
                (0x04, 2),
                (0x04, 3),
                (0x08, 1),
                (0x08, 2),
                (0x08, 3),
            ]
        );
    }

    #[test]
    fn unchanged_lights_that_are_on_are_restarted() {
        let same = lighting([0, 1, 0, 2], 4);
        assert_eq!(
            order(&same, &same),
            [(0x04, 1), (0x04, 3), (0x08, 1), (0x08, 3)]
        );
    }
}
