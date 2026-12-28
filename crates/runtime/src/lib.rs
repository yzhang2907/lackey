//! Device service: one dedicated thread owns the vendor channel, heartbeat, gesture state machine,
//! injector and action runner.
//!
//! The command line's `lackey run` and the desktop app share this layer. The outside sends
//! commands, reads snapshots and receives events through [`Service`]; the device thread never
//! blocks on the UI, and the UI never touches the device directly.
//!
//! Life cycle: enumerate the receiver → open → host takes control `01 01 10 00 03` → heartbeat
//! every 0.8 s → event loop → on stop, release all keys and hand control back `01 01 10 00 00`. If
//! the receiver disappears, go back to enumerating, retrying every second.

#![forbid(unsafe_code)]

mod device;
mod error;
mod lighting;
mod retry;
mod service;
mod snapshot;
mod types;
mod worker;

use std::time::Duration;

pub use device::read_keymap;
pub use error::{Error, SettingValue};
pub use service::Service;
pub use snapshot::Snapshot;
pub use types::{Backends, Command, Config, DeviceInfo, Event, InjectorFactory, PowerInfo};

/// Heartbeat interval.
pub const HEARTBEAT_INTERVAL: Duration = Duration::from_millis(800);
/// How long without a heartbeat echo before the receiver counts as disconnected.
pub const ECHO_TIMEOUT: Duration = Duration::from_secs(5);
/// Retry interval when there is no receiver.
pub const RETRY_INTERVAL: Duration = Duration::from_secs(1);
/// Interval for rechecking the key unit's online state; key events and battery broadcasts also set
/// it to online immediately.
pub const ONLINE_RECHECK: Duration = Duration::from_secs(10);
/// Recheck interval while a key is held: if the key unit drops off, the release never arrives, so
/// this must be noticed quickly.
pub const ONLINE_RECHECK_HOLDING: Duration = Duration::from_secs(2);
/// How long a halo menu stays open without input before it closes automatically.
pub const HALO_TIMEOUT: Duration = Duration::from_secs(4);
/// Key owner number used when running a halo menu option.
pub const HALO_OWNER: u8 = 0xFE;
const PUMP_TIMEOUT: Duration = Duration::from_millis(20);
const REPLY_TIMEOUT: Duration = Duration::from_millis(1500);
