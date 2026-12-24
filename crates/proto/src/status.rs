//! Receiver / key unit status commands: online query, battery, heartbeat, host taking control.
//!
//! [CONFIRMED] The online query is answered by the receiver, so there is always a reply; look at
//! the status byte in it, and do not take "there is a reply" to mean "the key unit is online".

use crate::Error;

/// Studio-specific heartbeat `06 01 23 00 01`, about once a second; while it is sent continuously,
/// keys are reported as vendor events instead.
pub const HEARTBEAT: [u8; 5] = [0x06, 0x01, 0x23, 0x00, 0x01];
/// Device online state query `06 03 0a 01` (answered by the receiver).
pub const ONLINE_REQUEST: [u8; 4] = [0x06, 0x03, 0x0A, 0x01];
/// Battery query `01 01 02 01` (answered by the key unit; no reply when it is off).
pub const BATTERY_REQUEST: [u8; 4] = [0x01, 0x01, 0x02, 0x01];

/// Host takes control / hands it back (as used by VibeKey Lite): `01 01 10 00 03` software online,
/// `01 01 10 00 00` software offline.
pub const fn software_online(online: bool) -> [u8; 5] {
    [0x01, 0x01, 0x10, 0x00, if online { 0x03 } else { 0x00 }]
}

/// Whether this is an online state reply `06 03 0a 11 …`.
pub fn is_online_reply(frame: &[u8]) -> bool {
    frame.len() >= 5 && frame[0] & 0x1F == 0x06 && frame[1..4] == [0x03, 0x0A, 0x11]
}

/// Parse the online state; the status byte accepts only 0 / 1.
pub fn parse_online(frame: &[u8]) -> Result<bool, Error> {
    if !is_online_reply(frame) || frame[4] > 1 {
        return Err(Error::InvalidFrame);
    }
    Ok(frame[4] == 1)
}

/// Battery reading.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Battery {
    /// Voltage, millivolts.
    pub millivolts: u16,
    /// Percentage; treated as unknown outside 0–100.
    pub percent: Option<u8>,
    /// Charging state; treated as unknown when the field is missing or not 0 / 1.
    pub charging: Option<bool>,
}

/// Whether this is a battery reply `81 01 02 11 …`.
pub fn is_battery_reply(frame: &[u8]) -> bool {
    frame.len() >= 4 && frame[0] & 0x1F == 0x01 && frame[1..4] == [0x01, 0x02, 0x11]
}

/// Parse a battery reply.
///
/// [CONFIRMED] Studio's parser reads the voltage (frame offsets 4–5) and percentage (6–7) as
/// little-endian 16-bit values, with the charging state at offset 10. The percentage is not
/// estimated from the voltage.
pub fn parse_battery(frame: &[u8]) -> Result<Battery, Error> {
    if !is_battery_reply(frame) || frame.len() < 8 {
        return Err(Error::InvalidFrame);
    }
    let millivolts = u16::from_le_bytes([frame[4], frame[5]]);
    if millivolts == 0xFFFF {
        return Err(Error::InvalidFrame);
    }
    let level = u16::from_le_bytes([frame[6], frame[7]]);
    let charging = frame.get(10).and_then(|b| match b {
        0 => Some(false),
        1 => Some(true),
        _ => None,
    });
    Ok(Battery {
        millivolts,
        percent: (level <= 100).then_some(level as u8),
        charging,
    })
}

/// Position of the subtype byte in a notice frame (cmd `0x0B`).
pub const NOTICE_CMD: u8 = 0x0B;
/// Subtype of the battery broadcast notice.
pub const NOTICE_BATTERY: u8 = 0x7B;

/// Whether this is a battery broadcast `0b 7b …`. The device sends it on its own every few seconds,
/// without a request.
pub fn is_battery_notice(frame: &[u8]) -> bool {
    frame.len() >= 6 && frame[0] & 0x1F == NOTICE_CMD && frame[1] == NOTICE_BATTERY
}

/// Parse a battery broadcast.
///
/// [INFERRED] Frame offsets 2–3 are the little-endian voltage (millivolts) and offset 5 is the
/// percentage: in four samples taken on Linux on 2026-10-16, both voltage and percentage matched
/// the `01 01 02 01` reading that followed (`cf 0e` / `d0 0e` = 3791 / 3792 mV, `3c` = 60%). The
/// meaning of offset 6 (`c6`, `c1`, `c0`, `bb`) and offset 7 (always `01`) is unknown, so no
/// charging state is given here.
pub fn parse_battery_notice(frame: &[u8]) -> Result<Battery, Error> {
    if !is_battery_notice(frame) {
        return Err(Error::InvalidFrame);
    }
    let millivolts = u16::from_le_bytes([frame[2], frame[3]]);
    if millivolts == 0 || millivolts == 0xFFFF {
        return Err(Error::InvalidFrame);
    }
    Ok(Battery {
        millivolts,
        percent: (frame[5] <= 100).then_some(frame[5]),
        charging: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn online_status_uses_explicit_byte_not_heartbeat_ack() {
        assert_eq!(parse_online(&[6, 3, 0x0A, 0x11, 1]), Ok(true));
        assert_eq!(parse_online(&[6, 3, 0x0A, 0x11, 0]), Ok(false));
        assert_eq!(
            parse_online(&[6, 3, 0x0A, 0x11, 2]),
            Err(Error::InvalidFrame)
        );
        assert_eq!(parse_online(&HEARTBEAT), Err(Error::InvalidFrame));
        assert_eq!(software_online(true), [1, 1, 0x10, 0, 3]);
        assert_eq!(software_online(false), [1, 1, 0x10, 0, 0]);
    }

    #[test]
    fn battery_fields_follow_studio_parser() {
        let frame = [0x81, 1, 2, 0x11, 0xF6, 0x0C, 0x0A, 0, 0xC8, 1, 1, 0];
        assert_eq!(
            parse_battery(&frame),
            Ok(Battery {
                millivolts: 3318,
                percent: Some(10),
                charging: Some(true)
            })
        );
        let short = [0x81, 1, 2, 0x11, 0xDD, 0x0D, 0x1E, 0, 0xF1, 1];
        assert_eq!(
            parse_battery(&short),
            Ok(Battery {
                millivolts: 3549,
                percent: Some(30),
                charging: None
            })
        );
        let odd = [0x81, 1, 2, 0x11, 0x00, 0x10, 0xC8, 0, 0, 0, 7];
        assert_eq!(
            parse_battery(&odd),
            Ok(Battery {
                millivolts: 4096,
                percent: None,
                charging: None
            })
        );
        assert_eq!(
            parse_battery(&[0x81, 1, 2, 0x11, 0xFF, 0xFF, 0, 0]),
            Err(Error::InvalidFrame)
        );
        assert_eq!(
            parse_battery(&[0x81, 1, 2, 0x11, 0, 0]),
            Err(Error::InvalidFrame)
        );
        assert_eq!(
            parse_battery(&[0x81, 1, 2, 0x01, 0, 0, 0, 0]),
            Err(Error::InvalidFrame)
        );
    }

    #[test]
    fn battery_notice_matches_polled_reading() {
        let notice = [0x0B, 0x7B, 0xCF, 0x0E, 0x00, 0x3C, 0xC6, 0x01, 0, 0, 0, 0];
        assert!(is_battery_notice(&notice));
        assert_eq!(
            parse_battery_notice(&notice),
            Ok(Battery {
                millivolts: 3791,
                percent: Some(60),
                charging: None
            })
        );
        let older = [0x0B, 0x7B, 0x15, 0x0F, 0x00, 0x46, 0xC1, 0x01];
        assert_eq!(parse_battery_notice(&older).unwrap().percent, Some(70));
        assert_eq!(parse_battery_notice(&older).unwrap().millivolts, 3861);
        assert_eq!(
            parse_battery_notice(&[0x0B, 0x7C, 0xCF, 0x0E, 0, 0x3C]),
            Err(Error::InvalidFrame)
        );
        assert_eq!(
            parse_battery_notice(&[0x0B, 0x7B, 0, 0, 0, 0x3C]),
            Err(Error::InvalidFrame)
        );
        assert!(!is_battery_reply(&notice));
    }
}
