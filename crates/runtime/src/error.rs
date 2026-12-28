use std::fmt;

use lackey_i18n::tr;

/// Why a command to the device failed. The text follows the current language.
#[derive(Debug)]
pub enum Error {
    /// No receiver is connected.
    NotConnected,
    /// The exchange with the device failed.
    Device(lackey_hid::Error),
    /// The device answered, but the answer or the request is not valid.
    Protocol(lackey_proto::Error),
    /// The keys stored on the device do not make a valid keymap.
    Keymap(lackey_host::Error),
    /// A light write was not acknowledged.
    LightingUnconfirmed(lackey_hid::Error),
    /// The lights read back after a write differ from what was written.
    LightingNotApplied,
    /// A setting read back after a write differs from what was written.
    NotApplied {
        /// The value that was written.
        expected: SettingValue,
        /// The value actually stored on the device.
        actual: SettingValue,
    },
    /// The noise reduction level read back after a write differs from what was written.
    NoiseReductionNotApplied {
        /// The level that was written.
        expected: u8,
        /// The level actually stored on the device.
        actual: u8,
    },
}

/// Value of a device setting, as shown in [`Error::NotApplied`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingValue {
    /// A switch.
    Bool(bool),
    /// A number, such as a delay in seconds.
    Number(u32),
}

impl fmt::Display for SettingValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SettingValue::Bool(value) => value.fmt(f),
            SettingValue::Number(value) => value.fmt(f),
        }
    }
}

impl From<bool> for SettingValue {
    fn from(value: bool) -> Self {
        SettingValue::Bool(value)
    }
}

impl From<u32> for SettingValue {
    fn from(value: u32) -> Self {
        SettingValue::Number(value)
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::NotConnected => f.write_str(&tr!("Receiver not connected")),
            Error::Device(e) => e.fmt(f),
            Error::Protocol(e) => e.fmt(f),
            Error::Keymap(e) => e.fmt(f),
            Error::LightingUnconfirmed(e) => {
                f.write_str(&tr!("The device did not confirm the light change: {e}"))
            }
            Error::LightingNotApplied => {
                f.write_str(&tr!("The device did not apply the light settings"))
            }
            Error::NotApplied { expected, actual } => f.write_str(&tr!(
                "The device did not apply the new value: got {actual}, expected {expected}"
            )),
            Error::NoiseReductionNotApplied {
                expected: level,
                actual,
            } => f.write_str(&tr!(
                "The device did not apply the noise reduction level: got {}, expected {level}",
                actual
            )),
        }
    }
}

impl std::error::Error for Error {
    /// `Device`, `Protocol` and `Keymap` show the wrapped error as it is, so they pass on its cause
    /// rather than repeating its text in the chain.
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Error::Device(e) => e.source(),
            Error::Protocol(e) => e.source(),
            Error::Keymap(e) => e.source(),
            Error::LightingUnconfirmed(e) => Some(e),
            Error::NotConnected
            | Error::LightingNotApplied
            | Error::NotApplied { .. }
            | Error::NoiseReductionNotApplied { .. } => None,
        }
    }
}

impl From<lackey_hid::Error> for Error {
    fn from(e: lackey_hid::Error) -> Self {
        Error::Device(e)
    }
}

impl From<lackey_proto::Error> for Error {
    fn from(e: lackey_proto::Error) -> Self {
        Error::Protocol(e)
    }
}

impl From<lackey_host::Error> for Error {
    fn from(e: lackey_host::Error) -> Self {
        Error::Keymap(e)
    }
}

#[cfg(test)]
mod tests {
    use std::error::Error as _;

    use super::*;

    // No language is set in tests, so the texts are in the default English.

    #[test]
    fn wrapped_errors_read_the_same_as_the_error_they_wrap() {
        let error = Error::from(lackey_hid::Error::Timeout);
        assert_eq!(error.to_string(), lackey_hid::Error::Timeout.to_string());
        assert!(error.source().is_none());
        let error = Error::from(lackey_proto::Error::InvalidFrame);
        assert_eq!(
            error.to_string(),
            lackey_proto::Error::InvalidFrame.to_string()
        );
    }

    #[test]
    fn the_cause_can_be_reached_through_the_chain() {
        let hid = || lackey_hid::Error::Protocol(lackey_proto::Error::InvalidFrame);
        let is_frame = |e: &(dyn std::error::Error + 'static)| {
            e.downcast_ref() == Some(&lackey_proto::Error::InvalidFrame)
        };
        assert!(is_frame(Error::Device(hid()).source().unwrap()));
        let unconfirmed = Error::LightingUnconfirmed(hid());
        assert!(is_frame(unconfirmed.source().unwrap().source().unwrap()));
    }

    #[test]
    fn values_that_were_not_applied_are_named() {
        let error = Error::NotApplied {
            expected: 3600.into(),
            actual: 0.into(),
        };
        assert_eq!(
            error.to_string(),
            "The device did not apply the new value: got 0, expected 3600"
        );
        let error = Error::NotApplied {
            expected: true.into(),
            actual: false.into(),
        };
        assert_eq!(
            error.to_string(),
            "The device did not apply the new value: got false, expected true"
        );
        let error = Error::NoiseReductionNotApplied {
            expected: 1,
            actual: 0,
        };
        assert_eq!(
            error.to_string(),
            "The device did not apply the noise reduction level: got 0, expected 1"
        );
    }
}
