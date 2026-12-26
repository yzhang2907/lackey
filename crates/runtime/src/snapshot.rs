//! Status snapshot and the rules for its keymap and error text.

use lackey_host::{HostKeymap, LayerLighting};
use lackey_proto::Battery;

use crate::Config;

/// Status snapshot readable from outside.
#[derive(Debug, Clone, Default)]
pub struct Snapshot {
    /// The vendor channel is open.
    pub connected: bool,
    /// The key unit is online (the status byte in the receiver's answer); `None` when unknown.
    pub online: Option<bool>,
    /// Most recent battery reading (query or broadcast).
    pub battery: Option<Battery>,
    /// Current host keymap.
    pub keymap: Option<HostKeymap>,
    /// Number of heartbeats sent.
    pub heartbeats: u64,
    /// Number of heartbeat echoes received.
    pub echoes: u64,
    /// Number of key edges injected.
    pub injected: u64,
    /// Most recent error text.
    pub last_error: Option<String>,
    /// Paused for idling: control has been handed back, waiting for device activity.
    pub paused: bool,
    /// Standby state reported by the device (notice 0x0D).
    pub standby: Option<bool>,
    /// Key unit link (notice 0x0B).
    pub link: Option<bool>,
    /// MO layers currently held, bottom to top; empty means only the base layer.
    pub active_layers: Vec<u8>,
    /// Effective backlight for the current set of active layers; `None` = leave the lights alone.
    pub effective_lighting: Option<LayerLighting>,
}

/// Snapshot at service startup: the keymap from the config, and any error from before startup.
pub(crate) fn initial_snapshot(config: &Config) -> Snapshot {
    Snapshot {
        keymap: config.keymap.clone(),
        last_error: config.startup_error.clone(),
        ..Snapshot::default()
    }
}

/// A new keymap is installed: write it to the snapshot; a keymap file error from startup no longer
/// holds, so clear it if it is still showing.
pub(crate) fn keymap_installed(
    snapshot: &mut Snapshot,
    map: HostKeymap,
    startup_error: Option<&str>,
) {
    snapshot.keymap = Some(map);
    if let Some(text) = startup_error {
        clear_error_if(snapshot, text);
    }
}

/// Clear `last_error` only if it is still `text`; if another error came later, keep that one.
pub(crate) fn clear_error_if(snapshot: &mut Snapshot, text: &str) {
    if snapshot.last_error.as_deref() == Some(text) {
        snapshot.last_error = None;
    }
}
