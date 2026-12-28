//! Device settings commands: light parameters, microphone noise reduction, firmware / receiver
//! versions.
//!
//! Read commands are always safe. The only write command implemented is the light write that olanzi
//! measured on macOS; the parameter formats of other writes such as noise reduction are unclear, so
//! they are not provided.

use crate::Error;

/// Light parameter query `01 0b 88 01`.
pub const LIGHTING_REQUEST: [u8; 4] = [0x01, 0x0B, 0x88, 0x01];
/// Microphone noise reduction query `01 01 90 01`.
pub const NOISE_REDUCTION_REQUEST: [u8; 4] = [0x01, 0x01, 0x90, 0x01];
/// Key unit firmware version query `01 04 04 01` (no reply when the key unit is off).
pub const FIRMWARE_VERSION_REQUEST: [u8; 4] = [0x01, 0x04, 0x04, 0x01];
/// Receiver firmware version query `06 02 03 01` (answered by the receiver).
pub const DONGLE_VERSION_REQUEST: [u8; 4] = [0x06, 0x02, 0x03, 0x01];

/// Parameters of one light (one group each for keys 1–3 and the knob: 4 groups of 5 bytes).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct IndicatorLight {
    /// Effect: 0 off, 1 solid, 2 breathe.
    pub kind: u8,
    pub work_time: u8,
    pub breathe_level: u8,
    /// Breathe brightness, 0–20.
    pub breathe_brightness: u8,
    /// Solid brightness, 0–20.
    pub always_on_brightness: u8,
}

impl IndicatorLight {
    const fn bytes(self) -> [u8; 5] {
        [
            self.kind,
            self.work_time,
            self.breathe_level,
            self.breathe_brightness,
            self.always_on_brightness,
        ]
    }
}

/// Overall light parameters.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Lighting {
    /// Light mode, 0–2.
    pub mode: u8,
    /// All-on brightness, 0–20.
    pub brightness: u8,
    /// The four lights: key 1, key 2, key 3, knob.
    pub lights: [IndicatorLight; 4],
}

/// Whether this is a light read reply `81 0b 88 11 …`.
pub fn is_lighting_reply(frame: &[u8]) -> bool {
    frame.len() >= 4 && frame[0] & 0x1F == 0x01 && frame[1..4] == [0x0B, 0x88, 0x11]
}

/// Parse a light read reply: the mode is at offset 6 and the brightness at 7, followed by four
/// groups of light parameters from offset 8, 5 bytes each.
///
/// [CONFIRMED] The layout comes from olanzi's measurements on macOS and from disassembling Studio;
/// unknown fields are kept as they are.
pub fn parse_lighting(frame: &[u8]) -> Result<Lighting, Error> {
    if !is_lighting_reply(frame) || frame.len() < 28 {
        return Err(Error::InvalidFrame);
    }
    let light = |i: usize| {
        let b = 8 + 5 * i;
        IndicatorLight {
            kind: frame[b],
            work_time: frame[b + 1],
            breathe_level: frame[b + 2],
            breathe_brightness: frame[b + 3],
            always_on_brightness: frame[b + 4],
        }
    };
    Ok(Lighting {
        mode: frame[6],
        brightness: frame[7],
        lights: [light(0), light(1), light(2), light(3)],
    })
}

/// Generate the sequence of write commands needed to change `expected` into `desired` (each command
/// changes only one field but carries the complete record).
///
/// [CONFIRMED] Mask 1 mode, 2 all-on brightness, 4 effect, 0x20 breathe brightness, 0x40 solid
/// brightness; offset 5 is the light index.
/// [INFERRED] Mask 0x08 is the work time (measured by vibed). Breathe parameters must not be
/// changed.
/// One light write command: the mask selects the field, `focus` selects the light, and the frame
/// carries the complete desired record.
pub fn lighting_write_frame(desired: &Lighting, mask: u8, focus: u8) -> Vec<u8> {
    let mut f = vec![
        0x01,
        0x0B,
        0x88,
        0x04,
        mask,
        focus,
        desired.mode,
        desired.brightness,
    ];
    for light in &desired.lights {
        f.extend_from_slice(&light.bytes());
    }
    f
}

pub fn lighting_writes(desired: &Lighting, expected: &Lighting) -> Result<Vec<Vec<u8>>, Error> {
    let frame = |mask: u8, focus: u8| lighting_write_frame(desired, mask, focus);
    let mut writes = Vec::new();
    if desired.mode != expected.mode {
        if desired.mode > 2 {
            return Err(Error::InvalidFrame);
        }
        writes.push(frame(1, 0));
    }
    if desired.brightness != expected.brightness {
        if desired.brightness > 20 {
            return Err(Error::InvalidFrame);
        }
        writes.push(frame(2, 0));
    }
    for (i, (new, old)) in desired
        .lights
        .iter()
        .zip(expected.lights.iter())
        .enumerate()
    {
        if old.breathe_level != new.breathe_level {
            return Err(Error::InvalidFrame);
        }
        if new.work_time != old.work_time {
            // [INFERRED] Mask 0x08 = work time (field bit order 0x04 << 1); vibed measured it as
            // writable on firmware 4.4.2. In working mode the effect goes out after showing for
            // this long; 255 is roughly always on.
            writes.push(frame(0x08, i as u8));
        }
        if new.breathe_brightness != old.breathe_brightness {
            if new.breathe_brightness > 20 {
                return Err(Error::InvalidFrame);
            }
            writes.push(frame(0x20, i as u8));
        }
        if new.always_on_brightness != old.always_on_brightness {
            if new.always_on_brightness > 20 {
                return Err(Error::InvalidFrame);
            }
            writes.push(frame(0x40, i as u8));
        }
        if new.kind != old.kind {
            // 0 off, 1 solid, 2 breathe. olanzi measured breathe only on key 1; doitian's Windows
            // tool confirmed through vendor SDK read-back that all four channels accept workType=2,
            // so it is allowed for all four lights.
            if new.kind > 2 {
                return Err(Error::InvalidFrame);
            }
            writes.push(frame(4, i as u8));
        }
    }
    Ok(writes)
}

/// Whether this is the light write acknowledgement matching the given write request (access 0x14,
/// with the same mask, light index and changed field).
pub fn matches_lighting_write_reply(frame: &[u8], request: &[u8]) -> bool {
    if frame.len() < 28
        || request.len() < 28
        || frame[0] & 0x1F != 0x01
        || frame[1..4] != [0x0B, 0x88, 0x14]
    {
        return false;
    }
    if frame[4] != request[4] || frame[5] != request[5] || request[5] >= 4 {
        return false;
    }
    let base = 8 + 5 * usize::from(request[5]);
    let offset = match request[4] {
        1 => 6,
        2 => 7,
        4 => base,
        0x08 => base + 1,
        0x20 => base + 3,
        0x40 => base + 4,
        _ => return false,
    };
    frame[offset] == request[offset]
}

/// Microphone noise reduction read reply: one (low, high) pair for each of the two microphones.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct NoiseReduction {
    pub raw: [u8; 4],
}

/// Whether this is a noise reduction read reply `81 01 90 11 …`.
pub fn is_noise_reduction_reply(frame: &[u8]) -> bool {
    frame.len() >= 8 && frame[0] & 0x1F == 0x01 && frame[1..4] == [0x01, 0x90, 0x11]
}

/// Parse a noise reduction read reply; [INFERRED] the four bytes are "low / high for each of the
/// two microphones", sample `00 64 00 64`.
pub fn parse_noise_reduction(frame: &[u8]) -> Result<NoiseReduction, Error> {
    if !is_noise_reduction_reply(frame) {
        return Err(Error::InvalidFrame);
    }
    Ok(NoiseReduction {
        raw: [frame[4], frame[5], frame[6], frame[7]],
    })
}

/// Version number triple.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Version(pub u8, pub u8, pub u8);

impl core::fmt::Display for Version {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "{}.{}.{}", self.0, self.1, self.2)
    }
}

/// Whether this is a key unit firmware version reply `81 04 04 11 …`.
pub fn is_firmware_version_reply(frame: &[u8]) -> bool {
    frame.len() >= 7 && frame[0] & 0x1F == 0x01 && frame[1..4] == [0x04, 0x04, 0x11]
}

/// Whether this is a receiver version reply `06 02 03 11 …`.
pub fn is_dongle_version_reply(frame: &[u8]) -> bool {
    frame.len() >= 7 && frame[0] & 0x1F == 0x06 && frame[1..4] == [0x02, 0x03, 0x11]
}

/// Parse a version reply: the first three payload bytes are major, minor and patch (sample `04 04
/// 02` = 4.4.2).
///
/// [INFERRED] The exact offset of the version triple in the reply is inferred, only from olanzi's
/// `… 04 04 02 …` sample, to directly follow the access byte; this function tries offset 4 first
/// and, if that is 0, searches onward for the first non-zero triple, pending confirmation on a real
/// device.
pub fn parse_version(frame: &[u8]) -> Result<Version, Error> {
    if !(is_firmware_version_reply(frame) || is_dongle_version_reply(frame)) {
        return Err(Error::InvalidFrame);
    }
    // [CONFIRMED fw 4.6.3] In full replies the version number is at frame offsets 10–12:
    // receiver `06 02 03 11 41 00 00 16 28 00 04 06 03 …`,
    // key unit `81 04 04 11 41 00 00 28 28 01 04 06 03 …` (vibekey-elements reads the same
    // offsets).
    // The first non-zero byte is `0x41`, which the heuristic below would read as 65.0.0, so it is
    // kept only for short frames.
    if frame.len() >= 13 && frame[10] != 0 {
        return Ok(Version(frame[10], frame[11], frame[12]));
    }
    let payload = &frame[4..];
    let start = payload
        .iter()
        .position(|b| *b != 0)
        .ok_or(Error::InvalidFrame)?;
    if start + 3 > payload.len() {
        return Err(Error::InvalidFrame);
    }
    Ok(Version(
        payload[start],
        payload[start + 1],
        payload[start + 2],
    ))
}

// ---- Power and microphone (from vibed's recovery of the Studio SDK; writes are verified by
// reading back, not by relying on the acknowledgement format) ----

/// Standby state query `01 01 0d 01` (reply byte 4: 0 / 1).
pub const STANDBY_STATE_REQUEST: [u8; 4] = [0x01, 0x01, 0x0D, 0x01];
/// Standby delay query `01 01 2c 01` (u32 little-endian from reply offset 4, seconds).
pub const STANDBY_DELAY_REQUEST: [u8; 4] = [0x01, 0x01, 0x2C, 0x01];
/// Sleep / auto power-off delay query `01 01 42 01` (u32 little-endian, seconds; 0 = never).
pub const SLEEP_DELAY_REQUEST: [u8; 4] = [0x01, 0x01, 0x42, 0x01];
/// Microphone switch query `01 01 2a 01` (byte 4: 0 / 1).
pub const MIC_ENABLE_REQUEST: [u8; 4] = [0x01, 0x01, 0x2A, 0x01];

/// Sleep delay options offered by Studio (seconds); 0 means never.
pub const SLEEP_DELAY_CHOICES: [u32; 5] = [0, 3600, 7200, 10800, 14400];
/// The fixed low / high parameters Studio uses when writing noise reduction.
pub const NOISE_REDUCTION_STUDIO_PARAMS: (u16, u16) = (1600, 1000);

/// Build a u32 write command: `01 01 <cmd> 02 <seconds LE>`.
const fn write_u32(cmd: u8, value: u32) -> [u8; 8] {
    let b = value.to_le_bytes();
    [0x01, 0x01, cmd, 0x02, b[0], b[1], b[2], b[3]]
}

/// Standby delay write command. [INFERRED] From the SDK recovery; vibed read it back successfully
/// on firmware 4.4.0.
pub const fn standby_delay_write(seconds: u32) -> [u8; 8] {
    write_u32(0x2C, seconds)
}

/// Sleep delay write command. [INFERRED] As above.
pub const fn sleep_delay_write(seconds: u32) -> [u8; 8] {
    write_u32(0x42, seconds)
}

/// Microphone switch write command `01 01 2a 00 <0|1>`. [INFERRED]
pub const fn mic_enable_write(enabled: bool) -> [u8; 5] {
    [0x01, 0x01, 0x2A, 0x00, if enabled { 1 } else { 0 }]
}

/// The noise reduction levels Studio writes. A reply may hold any byte, so
/// [`NoiseReductionSetting::level`] stays a raw number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum NoiseReductionLevel {
    /// Level 0.
    Off = 0,
    /// Level 1.
    On = 1,
}

impl NoiseReductionLevel {
    /// The level with this number; `None` for anything but 0 and 1.
    pub const fn from_number(number: u8) -> Option<NoiseReductionLevel> {
        match number {
            0 => Some(NoiseReductionLevel::Off),
            1 => Some(NoiseReductionLevel::On),
            _ => None,
        }
    }

    /// The number sent to the device.
    pub const fn number(self) -> u8 {
        self as u8
    }
}

/// Noise reduction write command `01 01 90 04 <level> <low LE> <high LE>`. [INFERRED] Studio uses
/// low 1600, high 1000.
pub fn noise_reduction_write(level: NoiseReductionLevel, low: u16, high: u16) -> [u8; 9] {
    let l = low.to_le_bytes();
    let h = high.to_le_bytes();
    [
        0x01,
        0x01,
        0x90,
        0x04,
        level.number(),
        l[0],
        l[1],
        h[0],
        h[1],
    ]
}

fn is_reply_of(frame: &[u8], cmd: u8) -> bool {
    frame.len() >= 5
        && frame[0] & 0x1F == 0x01
        && frame[1] == 0x01
        && frame[2] == cmd
        && frame[3] == 0x11
}

/// Whether this is a standby state reply.
pub fn is_standby_state_reply(frame: &[u8]) -> bool {
    is_reply_of(frame, 0x0D)
}
/// Whether this is a standby delay reply.
pub fn is_standby_delay_reply(frame: &[u8]) -> bool {
    is_reply_of(frame, 0x2C) && frame.len() >= 8
}
/// Whether this is a sleep delay reply.
pub fn is_sleep_delay_reply(frame: &[u8]) -> bool {
    is_reply_of(frame, 0x42) && frame.len() >= 8
}
/// Whether this is a microphone switch reply.
pub fn is_mic_enable_reply(frame: &[u8]) -> bool {
    is_reply_of(frame, 0x2A)
}

/// Parse the boolean in byte 4.
pub fn parse_bool_reply(frame: &[u8]) -> Result<bool, Error> {
    match frame.get(4) {
        Some(0) => Ok(false),
        Some(1) => Ok(true),
        _ => Err(Error::InvalidFrame),
    }
}

/// Parse the little-endian u32 from offset 4.
pub fn parse_u32_reply(frame: &[u8]) -> Result<u32, Error> {
    if frame.len() < 8 {
        return Err(Error::InvalidFrame);
    }
    Ok(u32::from_le_bytes([frame[4], frame[5], frame[6], frame[7]]))
}

/// Structured interpretation of a noise reduction read reply: level at 4, low u16 at 5, high u16
/// at 7.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct NoiseReductionSetting {
    pub level: u8,
    pub low: u16,
    pub high: u16,
}

/// Parse a noise reduction reply using the layout recovered from the SDK. [INFERRED]
pub fn parse_noise_reduction_setting(frame: &[u8]) -> Result<NoiseReductionSetting, Error> {
    if !is_noise_reduction_reply(frame) || frame.len() < 9 {
        return Err(Error::InvalidFrame);
    }
    Ok(NoiseReductionSetting {
        level: frame[4],
        low: u16::from_le_bytes([frame[5], frame[6]]),
        high: u16::from_le_bytes([frame[7], frame[8]]),
    })
}

/// Notice subtype: standby state change (byte 2).
pub const NOTICE_STANDBY: u8 = 0x0D;
/// Notice subtype: key unit link (bit 0 of byte 2).
pub const NOTICE_LINK: u8 = 0x0B;

/// Parse a standby / link notice; returns `(subtype, value)`, or `None` for other notices.
pub fn parse_state_notice(frame: &[u8]) -> Option<(u8, u8)> {
    if frame.len() < 3 || frame[0] & 0x1F != 0x0B {
        return None;
    }
    match frame[1] {
        NOTICE_STANDBY => Some((NOTICE_STANDBY, frame[2])),
        NOTICE_LINK => Some((NOTICE_LINK, frame[2] & 1)),
        _ => None,
    }
}

#[cfg(test)]
mod power_tests {
    use super::*;

    #[test]
    fn power_and_mic_commands_and_replies() {
        assert_eq!(sleep_delay_write(3600), [1, 1, 0x42, 2, 0x10, 0x0E, 0, 0]);
        assert_eq!(standby_delay_write(300), [1, 1, 0x2C, 2, 0x2C, 0x01, 0, 0]);
        assert_eq!(mic_enable_write(true), [1, 1, 0x2A, 0, 1]);
        assert_eq!(
            noise_reduction_write(NoiseReductionLevel::On, 1600, 1000),
            [1, 1, 0x90, 4, 1, 0x40, 0x06, 0xE8, 0x03]
        );
        let sleep = [0x81, 1, 0x42, 0x11, 0x10, 0x0E, 0, 0];
        assert!(is_sleep_delay_reply(&sleep));
        assert_eq!(parse_u32_reply(&sleep), Ok(3600));
        assert!(!is_standby_delay_reply(&sleep));
        assert_eq!(parse_bool_reply(&[0x81, 1, 0x0D, 0x11, 1]), Ok(true));
        assert_eq!(
            parse_bool_reply(&[0x81, 1, 0x0D, 0x11, 2]),
            Err(Error::InvalidFrame)
        );
        let nr = parse_noise_reduction_setting(&[0x81, 1, 0x90, 0x11, 1, 0x40, 0x06, 0xE8, 0x03])
            .unwrap();
        assert_eq!(
            nr,
            NoiseReductionSetting {
                level: 1,
                low: 1600,
                high: 1000
            }
        );
        assert_eq!(
            parse_state_notice(&[0x0B, 0x0D, 1]),
            Some((NOTICE_STANDBY, 1))
        );
        assert_eq!(
            parse_state_notice(&[0x0B, 0x0B, 0x03]),
            Some((NOTICE_LINK, 1))
        );
        assert_eq!(parse_state_notice(&[0x0B, 0x7B, 0]), None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_lighting() -> Vec<u8> {
        // Sample from olanzi's docs: `00 00 02 07 02 | 0a 02 07 02 02 | 0a 02 07 02 01 | 0a 02 07
        // 02 00` preceded by `81 0b 88 11 00 00 mode brightness`
        let mut f = vec![0x81, 0x0B, 0x88, 0x11, 0, 0, 1, 10];
        f.extend_from_slice(&[
            0, 0, 2, 7, 2, 0x0a, 2, 7, 2, 2, 0x0a, 2, 7, 2, 1, 0x0a, 2, 7, 2, 0,
        ]);
        f
    }

    #[test]
    fn lighting_round_trip_and_write_masks() {
        let frame = sample_lighting();
        let lighting = parse_lighting(&frame).unwrap();
        assert_eq!((lighting.mode, lighting.brightness), (1, 10));
        assert_eq!(lighting.lights[1].kind, 0x0a);
        assert_eq!(lighting.lights[3].always_on_brightness, 0);
        let mut desired = lighting.clone();
        desired.brightness = 15;
        desired.lights[0].kind = 2;
        desired.lights[3].always_on_brightness = 5;
        let writes = lighting_writes(&desired, &lighting).unwrap();
        assert_eq!(writes.len(), 3);
        // Order: mode, all-on brightness, then light by light in index order (breathe brightness,
        // solid brightness, effect).
        assert_eq!(&writes[0][..6], &[1, 0x0B, 0x88, 4, 2, 0]);
        assert_eq!(&writes[1][..6], &[1, 0x0B, 0x88, 4, 4, 0]);
        assert_eq!(&writes[2][..6], &[1, 0x0B, 0x88, 4, 0x40, 3]);
        assert_eq!(writes[0].len(), 28);
        let mut ack = writes[2].clone();
        ack[0] = 0x81;
        ack[3] = 0x14;
        assert!(matches_lighting_write_reply(&ack, &writes[2]));
        ack[8 + 5 * 3 + 4] = 9;
        assert!(!matches_lighting_write_reply(&ack, &writes[2]));
        let mut bad = lighting.clone();
        bad.brightness = 21;
        assert_eq!(lighting_writes(&bad, &lighting), Err(Error::InvalidFrame));
        bad = lighting.clone();
        bad.lights[2].kind = 3;
        assert_eq!(lighting_writes(&bad, &lighting), Err(Error::InvalidFrame));
        let mut breathe = lighting.clone();
        breathe.lights[2].kind = 2;
        assert_eq!(lighting_writes(&breathe, &lighting).unwrap().len(), 1);
        // The work time is writable (mask 0x08, measured by vibed); breathe parameters still must
        // not be changed.
        let mut longer = lighting.clone();
        longer.lights[0].work_time = 255;
        let w = lighting_writes(&longer, &lighting).unwrap();
        assert_eq!(w.len(), 1);
        assert_eq!(&w[0][..6], &[1, 0x0B, 0x88, 4, 0x08, 0]);
        assert_eq!(
            lighting_write_frame(&longer, 0x08, 0),
            w[0],
            "a frame built on its own matches the minimal-difference sequence"
        );
        assert_eq!(
            lighting_write_frame(&longer, 4, 3)[..6],
            [1, 0x0B, 0x88, 4, 4, 3]
        );
        let mut ack = w[0].clone();
        ack[0] = 0x81;
        ack[3] = 0x14;
        assert!(matches_lighting_write_reply(&ack, &w[0]));
        bad = lighting.clone();
        bad.lights[0].breathe_level = 9;
        assert_eq!(lighting_writes(&bad, &lighting), Err(Error::InvalidFrame));
        assert_eq!(parse_lighting(&frame[..27]), Err(Error::InvalidFrame));
    }

    #[test]
    fn only_two_noise_reduction_levels_can_be_written() {
        for level in [NoiseReductionLevel::Off, NoiseReductionLevel::On] {
            assert_eq!(
                NoiseReductionLevel::from_number(level.number()),
                Some(level)
            );
        }
        assert_eq!(NoiseReductionLevel::from_number(2), None);
    }

    #[test]
    fn noise_reduction_and_versions() {
        let nr = parse_noise_reduction(&[0x81, 1, 0x90, 0x11, 0, 0x64, 0, 0x64]).unwrap();
        assert_eq!(nr.raw, [0, 0x64, 0, 0x64]);
        assert_eq!(
            parse_version(&[0x81, 4, 4, 0x11, 4, 4, 2, 0])
                .unwrap()
                .to_string(),
            "4.4.2"
        );
        assert_eq!(
            parse_version(&[0x06, 2, 3, 0x11, 0, 0, 4, 4, 2]).unwrap(),
            Version(4, 4, 2)
        );
        assert_eq!(
            parse_version(&[0x06, 2, 3, 0x11, 0, 0, 0]),
            Err(Error::InvalidFrame)
        );
        assert_eq!(
            parse_version(&[0x81, 1, 2, 0x11, 4, 4, 2]),
            Err(Error::InvalidFrame)
        );
    }

    #[test]
    fn full_version_replies_from_fw_4_6_3() {
        // Replies from real hardware (receiver and key unit both on 4.6.3).
        let receiver = [
            0x06, 0x02, 0x03, 0x11, 0x41, 0x00, 0x00, 0x16, 0x28, 0x00, 0x04, 0x06, 0x03, 0x26,
            0x09, 0x29, 0x09, 0x10,
        ];
        let key_unit = [
            0x81, 0x04, 0x04, 0x11, 0x41, 0x00, 0x00, 0x28, 0x28, 0x01, 0x04, 0x06, 0x03, 0x26,
            0x09, 0x29, 0x09, 0x10,
        ];
        assert_eq!(parse_version(&receiver).unwrap(), Version(4, 6, 3));
        assert_eq!(parse_version(&key_unit).unwrap(), Version(4, 6, 3));
    }
}
