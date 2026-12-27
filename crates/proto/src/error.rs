use core::fmt;

use lackey_i18n::tr;

/// Protocol-layer errors. They only describe facts of the "invalid frame" kind and do not include
/// transport errors.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    /// The report length or report ID does not match the vendor-channel format.
    InvalidFrame,
    /// The request exceeds the 64-byte plaintext limit.
    RequestTooLong,
    /// The number or layout of entries in the key configuration is invalid.
    InvalidEntries,
    /// The control number is outside the writable range.
    InvalidControl,
    /// The keycode is outside the range confirmed to work.
    UnsupportedKey,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            Error::InvalidFrame => tr!("The device sent something Lackey does not understand"),
            Error::RequestTooLong => {
                tr!("Lackey tried to send more than the 64 bytes the device accepts")
            }
            Error::InvalidEntries => tr!("The list of keys is incomplete or not valid"),
            Error::InvalidControl => tr!("The device has no control with this number"),
            Error::UnsupportedKey => tr!("This key is not known to work on the device"),
        };
        f.write_str(&text)
    }
}

impl std::error::Error for Error {}
