//! Public types of the service: configuration, events, commands and backends.

use std::sync::mpsc::Sender;
use std::time::Duration;

use lackey_host::{Halo, HostKeymap, Launcher, Transition};
use lackey_input::Injector;
use lackey_proto::settings::NoiseReductionSetting;
use lackey_proto::{Battery, KeyConfigReply, Lighting, NoiseReductionLevel, VendorKeyEvent};

use crate::Error;

/// Service configuration.
pub struct Config {
    /// Host keymap; `None` means generate it from the device's six-slot table at startup.
    pub keymap: Option<HostKeymap>,
    /// Only record, do not inject.
    pub dry_run: bool,
    /// Select the receiver by serial number.
    pub serial: Option<String>,
    /// How long the device may be idle before handing control back and stopping the heartbeat, so
    /// the firmware can enter standby on its own; `None` means never.
    pub idle_timeout: Option<Duration>,
    /// How long the halo wheel may go without input before it closes automatically.
    pub halo_timeout: Duration,
    /// An error from before startup (such as an unreadable keymap file); it goes into `last_error`
    /// as soon as the service starts, so the UI can see it.
    pub startup_error: Option<String>,
}

/// Events pushed to the outside.
#[derive(Debug, Clone)]
pub enum Event {
    /// The receiver has been opened.
    Connected,
    /// The receiver is gone; retrying.
    Disconnected,
    /// Physical control event, with the seconds since the service started.
    Key(VendorKeyEvent, f64),
    /// Output of the gesture state machine.
    Transitions(Vec<Transition>),
    /// Battery update.
    Battery(Battery),
    /// Open a halo menu, with the initially selected item.
    HaloShow(Halo, usize),
    /// The selected item of the halo menu changed.
    HaloSelect(usize),
    /// The halo menu closed (confirmed, cancelled or timed out).
    HaloHide,
    /// Idle timeout; control has been handed back.
    Paused,
    /// Activity detected; control taken again.
    Resumed,
    /// Error (injection, action, device).
    Error(String),
    /// The service has stopped.
    Stopped,
    /// The set of active layers changed (bottom to top).
    Layers(Vec<u8>),
    /// A new host keymap is in place (saved by the user, or the device table read late once the key
    /// unit woke up); its content is in the snapshot.
    KeymapChanged,
}

/// Commands sent to the device thread.
pub enum Command {
    /// Replace the host keymap; releases all held keys first.
    SetKeymap(HostKeymap),
    /// Read the six-slot table.
    ReadKeys(Sender<Result<Vec<KeyConfigReply>, Error>>),
    /// Write one slot and read it back.
    WriteKey(
        u8,
        Vec<lackey_proto::KeyEntry>,
        Sender<Result<KeyConfigReply, Error>>,
    ),
    /// Query the battery.
    QueryBattery(Sender<Result<Battery, Error>>),
    /// Read device information (versions, noise reduction, lights); read-only and safe.
    QueryInfo(Sender<DeviceInfo>),
    /// Write light parameters: pass the desired values; the service works out the minimal write
    /// sequence from the current read-back and confirms each write.
    SetLighting(Lighting, Sender<Result<Lighting, Error>>),
    /// Change the idle timeout; `None` means never pause.
    SetIdleTimeout(Option<Duration>),
    /// Change the halo wheel's auto-close time.
    SetHaloTimeout(Duration),
    /// Read the power and microphone settings.
    QueryPower(Sender<PowerInfo>),
    /// Write the sleep delay (seconds, 0 means never), verified by reading back.
    SetSleepDelay(u32, Sender<Result<u32, Error>>),
    /// Write the standby delay (seconds), verified by reading back.
    SetStandbyDelay(u32, Sender<Result<u32, Error>>),
    /// Microphone switch, verified by reading back.
    SetMicEnabled(bool, Sender<Result<bool, Error>>),
    /// Noise reduction level (low and high use Studio's fixed values), verified by reading back.
    SetNoiseReduction(
        NoiseReductionLevel,
        Sender<Result<NoiseReductionSetting, Error>>,
    ),
    /// Stop.
    Stop,
}

/// Power and microphone settings; items that could not be read are `None`.
#[derive(Debug, Clone, Default)]
pub struct PowerInfo {
    pub standby: Option<bool>,
    pub standby_delay: Option<u32>,
    pub sleep_delay: Option<u32>,
    pub mic_enabled: Option<bool>,
    pub noise_reduction: Option<NoiseReductionSetting>,
    pub errors: Vec<String>,
}

/// Read-only device information; items that could not be queried are `None`.
#[derive(Debug, Clone, Default)]
pub struct DeviceInfo {
    pub firmware: Option<String>,
    pub dongle_firmware: Option<String>,
    pub noise_reduction: Option<[u8; 4]>,
    pub lighting: Option<Lighting>,
    pub errors: Vec<String>,
}

/// Injector factory. May be called more than once: after a first failure (for example, macOS has
/// not granted the Accessibility permission yet) it is retried from time to time.
pub type InjectorFactory =
    Box<dyn FnMut() -> Result<Box<dyn Injector>, lackey_input::Error> + Send>;

/// Factories that build the injector and launcher; called on the device thread.
pub struct Backends {
    pub injector: InjectorFactory,
    pub launcher: Box<dyn FnOnce() -> Box<dyn Launcher> + Send>,
}

impl Backends {
    /// Default backends for the current platform.
    pub fn platform() -> Backends {
        Backends {
            injector: Box::new(lackey_input::open_default),
            launcher: Box::new(lackey_wm::open_default),
        }
    }
}
