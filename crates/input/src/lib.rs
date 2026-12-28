//! Platform backends that turn host actions into real input events.
//!
//! [`Injector`] is the platform-independent interface: keyboard entries are passed as HID usage
//! IDs, while mouse buttons, the wheel and pointer movement use relative amounts. Linux uses a
//! uinput virtual device (works on both X11 and Wayland); macOS uses CGEvent (needs the
//! Accessibility permission); Windows uses SendInput. The macOS and Windows backends have only been
//! checked by compiling, not yet verified on real machines.

#![deny(unsafe_code)]

use std::fmt;
use std::time::Instant;

use lackey_host::KeyEntry;
use lackey_i18n::tr;

pub use bridge::KeyBridge;
pub use lackey_proto::MouseButton;

pub mod bridge;
pub mod hid_usage;
#[cfg(target_os = "linux")]
pub mod linux;
#[cfg(target_os = "macos")]
pub mod macos;
#[cfg(any(target_os = "macos", test))]
mod repeat;
#[cfg(target_os = "windows")]
pub mod windows;

/// Injection errors.
#[derive(Debug)]
pub enum Error {
    /// There is no backend for the current platform yet.
    Unsupported(&'static str),
    /// A HID keycode with no corresponding platform keycode.
    UnmappedKey(u8),
    /// Low-level I/O failure (usually no permission for `/dev/uinput`).
    Io(std::io::Error),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Unsupported(platform) => {
                f.write_str(&tr!("Lackey cannot send keys on {platform} yet"))
            }
            Error::UnmappedKey(code) => {
                f.write_str(&tr!("This system has no key for code 0x{code:02X}"))
            }
            Error::Io(e) => f.write_str(&tr!("Could not send input: {e}")),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Error::Io(e) => Some(e),
            Error::Unsupported(_) | Error::UnmappedKey(_) => None,
        }
    }
}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Error::Io(e)
    }
}

/// Platform-independent injection interface. Implementations press a set of entries in order and
/// release them in reverse order.
pub trait Injector {
    /// Press a set of keyboard entries (modifiers before ordinary keys).
    fn press(&mut self, entries: &[KeyEntry]) -> Result<(), Error>;
    /// Release a set of keyboard entries (ordinary keys before modifiers).
    fn release(&mut self, entries: &[KeyEntry]) -> Result<(), Error>;
    /// Press / release a mouse button.
    fn mouse_button(&mut self, button: MouseButton, down: bool) -> Result<(), Error>;
    /// Wheel: positive vertical is up, positive horizontal is right.
    fn wheel(&mut self, vertical: i32, horizontal: i32) -> Result<(), Error>;
    /// Move the pointer relatively.
    fn pointer_move(&mut self, dx: i32, dy: i32) -> Result<(), Error>;
    /// Send the key repeat that is due, if any; called every few tens of milliseconds. The default
    /// does nothing, for platforms where the system repeats held keys.
    fn repeat(&mut self, _now: Instant) -> Result<(), Error> {
        Ok(())
    }
}

/// Open the default backend for the current platform.
pub fn open_default() -> Result<Box<dyn Injector>, Error> {
    #[cfg(target_os = "linux")]
    {
        Ok(Box::new(linux::UinputInjector::open()?))
    }
    #[cfg(target_os = "macos")]
    {
        Ok(Box::new(macos::CgEventInjector::open()?))
    }
    #[cfg(target_os = "windows")]
    {
        Ok(Box::new(windows::SendInputInjector::open()?))
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
    {
        Err(Error::Unsupported(std::env::consts::OS))
    }
}

/// Put entries in press order: modifiers first, the rest in their original order; reverse it to
/// release.
pub fn press_order(entries: &[KeyEntry]) -> Vec<KeyEntry> {
    let mut ordered: Vec<KeyEntry> = entries
        .iter()
        .copied()
        .filter(|e| e.is_modifier())
        .collect();
    ordered.extend(entries.iter().copied().filter(|e| !e.is_modifier()));
    ordered
}

/// Recording injector: only records calls, for testing the daemon logic.
#[derive(Debug, Default)]
pub struct RecordingInjector {
    /// `(entry, pressed)` in call order.
    pub keys: Vec<(KeyEntry, bool)>,
    /// Text record of mouse, wheel and movement calls.
    pub others: Vec<String>,
}

impl Injector for RecordingInjector {
    fn press(&mut self, entries: &[KeyEntry]) -> Result<(), Error> {
        self.keys
            .extend(press_order(entries).into_iter().map(|e| (e, true)));
        Ok(())
    }
    fn release(&mut self, entries: &[KeyEntry]) -> Result<(), Error> {
        self.keys
            .extend(press_order(entries).into_iter().rev().map(|e| (e, false)));
        Ok(())
    }
    fn mouse_button(&mut self, button: MouseButton, down: bool) -> Result<(), Error> {
        self.others.push(format!(
            "button{} {}",
            button.number(),
            if down { "down" } else { "up" }
        ));
        Ok(())
    }
    fn wheel(&mut self, vertical: i32, horizontal: i32) -> Result<(), Error> {
        self.others.push(format!("wheel {vertical} {horizontal}"));
        Ok(())
    }
    fn pointer_move(&mut self, dx: i32, dy: i32) -> Result<(), Error> {
        self.others.push(format!("move {dx} {dy}"));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn io_errors_keep_their_cause() {
        use std::error::Error as _;
        let error = Error::from(std::io::Error::other("no permission"));
        assert_eq!(error.source().unwrap().to_string(), "no permission");
        assert!(Error::UnmappedKey(1).source().is_none());
    }

    #[test]
    fn modifiers_go_down_first_and_up_last() {
        let combo = [
            KeyEntry::new(0x04),
            KeyEntry::new(0xE3),
            KeyEntry::new(0xE1),
        ];
        let mut rec = RecordingInjector::default();
        rec.press(&combo).unwrap();
        rec.release(&combo).unwrap();
        let codes: Vec<(u8, bool)> = rec.keys.iter().map(|(e, d)| (e.code, *d)).collect();
        assert_eq!(
            codes,
            vec![
                (0xE3, true),
                (0xE1, true),
                (0x04, true),
                (0x04, false),
                (0xE1, false),
                (0xE3, false)
            ]
        );
    }
}
