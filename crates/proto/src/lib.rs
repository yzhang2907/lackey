//! Pure-logic implementation of the AU05 (Ulanzi Vibe Key) vendor-channel protocol.
//!
//! This crate does no I/O and contains no platform code; it only encodes requests into the 64-byte
//! reports on the wire, decodes device replies into plaintext, and interprets the few kinds of
//! frames confirmed by measurement. All constants and field layouts come from the olanzi
//! repository's `docs/02-vibekey-protocol.md` and `docs/05-verification-log.md`; the doc comments
//! of each module state the strength of the evidence.

#![forbid(unsafe_code)]

pub mod control;
pub mod error;
pub mod event;
pub mod frame;
pub mod keyconfig;
pub mod settings;
pub mod status;
pub mod tea;

pub use control::Control;
pub use error::Error;
pub use event::VendorKeyEvent;
pub use keyconfig::{EntryKind, KeyConfigReply, KeyEntry, MouseButton, MouseCode};
pub use settings::{IndicatorLight, Lighting, NoiseReduction, NoiseReductionLevel, Version};
pub use status::Battery;

/// USB vendor ID.
pub const VENDOR_ID: u16 = 0xFFF1;
/// USB product ID.
pub const PRODUCT_ID: u16 = 0x00DD;
/// Usage page of the interface carrying the vendor channel (interface 3).
pub const VENDOR_USAGE_PAGE: u16 = 0xFFFC;
/// Report ID of mouse reports on the standard HID interface (interface 2).
pub const MOUSE_REPORT_ID: u8 = 0x02;
/// Report ID of keyboard reports on the standard HID interface (interface 2).
pub const KEYBOARD_REPORT_ID: u8 = 0x03;
