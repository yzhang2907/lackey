//! Layered keymap `HostKeymap`, compatible with olanzi's JSON format (versions 1–5).
//!
//! Layer 0 is the complete base mapping of the six controls; Layers 1–3 are sparse overrides, where
//! controls not recorded, or gestures marked as transparent, inherit from lower active layers. The
//! version number is determined by the content: whichever features are used decide the version
//! written. Version 6 is a lackey extension (pointer movement, mouse page entries, TG / TO / OSL
//! layer switches); olanzi rejects it, which is exactly what we want.

use std::collections::{BTreeSet, HashSet};

use serde::de::Error as _;
use serde::{Deserialize, Serialize};

use crate::action::{validate_entries, Halo, HostAction, KeyEntry, NamedHostAction};
use crate::lighting::LayerLighting;
use crate::Error;

/// Output behavior of a keyboard action.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LongPressBehavior {
    /// Follows the physical press / release (long press: held from reaching the threshold until
    /// release).
    Hold,
    /// Tap once.
    Tap,
    /// Tap N times in a burst.
    Burst,
    /// Press once to start holding, press the same control again to release; only for controls 0–3.
    Toggle,
}

/// Gestures that can be marked as transparent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ControlGesture {
    Press,
    DoublePress,
    LongPress,
}

/// Actions and output settings of one control on one layer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ControlActionMap {
    /// Control index 0–5.
    pub index: u8,
    /// Keyboard entries for a press; overridden by `press_action` when present.
    pub press: Vec<KeyEntry>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub double_press: Option<Vec<KeyEntry>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub long_press: Option<Vec<KeyEntry>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub press_action: Option<HostAction>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub double_press_action: Option<HostAction>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub long_press_action: Option<HostAction>,
    #[serde(default = "ControlActionMap::hold")]
    pub press_behavior: LongPressBehavior,
    #[serde(default = "ControlActionMap::two")]
    pub press_tap_count: u32,
    #[serde(default = "ControlActionMap::tap")]
    pub double_press_behavior: LongPressBehavior,
    #[serde(default = "ControlActionMap::two")]
    pub double_press_tap_count: u32,
    /// Old configs do not have this field; their long-press action stays held until physical
    /// release.
    #[serde(default = "ControlActionMap::hold")]
    pub long_press_behavior: LongPressBehavior,
    #[serde(default = "ControlActionMap::two")]
    pub long_press_tap_count: u32,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub inherited_gestures: BTreeSet<ControlGesture>,
}

impl ControlActionMap {
    const fn hold() -> LongPressBehavior {
        LongPressBehavior::Hold
    }
    const fn tap() -> LongPressBehavior {
        LongPressBehavior::Tap
    }
    const fn two() -> u32 {
        2
    }

    /// A control with only press keyboard entries.
    pub fn new(index: u8, press: Vec<KeyEntry>) -> ControlActionMap {
        ControlActionMap {
            index,
            press,
            double_press: None,
            long_press: None,
            press_action: None,
            double_press_action: None,
            long_press_action: None,
            press_behavior: LongPressBehavior::Hold,
            press_tap_count: 2,
            double_press_behavior: LongPressBehavior::Tap,
            double_press_tap_count: 2,
            long_press_behavior: LongPressBehavior::Hold,
            long_press_tap_count: 2,
            inherited_gestures: BTreeSet::new(),
        }
    }

    /// Effective action for a press.
    pub fn effective_press(&self) -> HostAction {
        self.press_action
            .clone()
            .unwrap_or_else(|| HostAction::Keyboard(self.press.clone()))
    }

    /// Effective action for a double press; `None` means off.
    pub fn effective_double_press(&self) -> Option<HostAction> {
        self.double_press_action
            .clone()
            .or_else(|| self.double_press.clone().map(HostAction::Keyboard))
    }

    /// Effective action for a long press; `None` means off.
    pub fn effective_long_press(&self) -> Option<HostAction> {
        self.long_press_action
            .clone()
            .or_else(|| self.long_press.clone().map(HostAction::Keyboard))
    }
}

/// Sparse layer: controls not configured here are looked up in lower active layers, ending at the
/// base layer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HostLayer {
    /// 1–3.
    pub id: u8,
    #[serde(default)]
    pub controls: Vec<ControlActionMap>,
    /// Backlight of this layer; missing = follow Layer 0.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lighting: Option<LayerLighting>,
}

/// Host keymap.
#[derive(Debug, Clone, PartialEq)]
pub struct HostKeymap {
    /// Always [`HostKeymap::VERSION`]; lackey's own format, not interchangeable with olanzi.
    pub version: u32,
    pub controls: Vec<ControlActionMap>,
    pub action_library: Vec<NamedHostAction>,
    pub layers: Vec<HostLayer>,
    /// Halo menus (a lackey extension).
    pub halos: Vec<Halo>,
    /// Layer 0 backlight; missing = leave the lights alone.
    pub lighting: Option<LayerLighting>,
    /// Light up a control while its toggle hold is on.
    pub toggle_hold_lights: bool,
    /// Double-press window, seconds.
    pub double_press_window: f64,
    /// Long-press threshold, seconds.
    pub long_press_threshold: f64,
}

impl HostKeymap {
    /// Content size limit: measured on the JSON written compactly, not counting whitespace such as
    /// indentation and newlines.
    pub const MAX_JSON_BYTES: usize = 32 * 1024;
    /// File size limit: anything larger is not parsed. Saved files are indented, so with many
    /// levels the file is several times larger than its content.
    pub const MAX_FILE_BYTES: usize = 1024 * 1024;

    /// One single-key action for each of the six controls, with default timing.
    pub fn new(controls: Vec<ControlActionMap>) -> HostKeymap {
        HostKeymap {
            version: Self::VERSION,
            controls,
            action_library: Vec::new(),
            layers: Vec::new(),
            halos: Vec::new(),
            lighting: None,
            toggle_hold_lights: false,
            double_press_window: 0.25,
            long_press_threshold: 0.5,
        }
    }

    /// Host mapping of the six factory keys, used as the draft for the first edit. The factory
    /// table stores ErrorRollOver for key 1 (0x01, which Studio uses as the microphone key);
    /// showing it as an "invalid code" on the host side is pointless, so it is written as "no
    /// action" here; when written back to the device, an empty entry still maps to 0x01.
    pub fn default_keymap() -> HostKeymap {
        HostKeymap::new(
            lackey_proto::Control::FACTORY_CODES
                .iter()
                .enumerate()
                .map(|(i, code)| {
                    let code = if *code == 0x01 { 0 } else { *code };
                    ControlActionMap::new(i as u8, vec![KeyEntry::new(code)])
                })
                .collect(),
        )
    }

    /// Generate a base mapping from the six-slot table read from the device; entries are kept as
    /// they are (including combos) and sorted by index.
    pub fn from_device_bindings(bindings: &[(u8, Vec<KeyEntry>)]) -> Result<HostKeymap, Error> {
        let mut sorted: Vec<&(u8, Vec<KeyEntry>)> = bindings.iter().collect();
        sorted.sort_by_key(|b| b.0);
        let map = HostKeymap::new(
            sorted
                .into_iter()
                .map(|(i, e)| ControlActionMap::new(*i, e.clone()))
                .collect(),
        );
        map.validate()?;
        Ok(map)
    }

    fn all_controls(&self) -> impl Iterator<Item = &ControlActionMap> {
        self.controls
            .iter()
            .chain(self.layers.iter().flat_map(|l| l.controls.iter()))
    }

    /// Set of active layers (bottom to top) → effective backlight: the highest active layer with a
    /// record, otherwise Layer 0's record.
    pub fn effective_lighting(&self, active: &[u8]) -> Option<&LayerLighting> {
        active
            .iter()
            .rev()
            .find_map(|id| {
                self.layers
                    .iter()
                    .find(|l| l.id == *id)
                    .and_then(|l| l.lighting.as_ref())
            })
            .or(self.lighting.as_ref())
    }

    /// The lights to show: the effective backlight, with the controls in `held` (those whose
    /// toggle hold is on) marked if the keymap asks for it. `None` = leave the lights alone. With
    /// `toggle_hold_lights`, a missing backlight counts as all off, so there is a state to go back
    /// to when the hold ends.
    pub fn lights_to_show(
        &self,
        active: &[u8],
        held: impl IntoIterator<Item = u8>,
    ) -> Option<LayerLighting> {
        let lighting = self.effective_lighting(active).copied();
        if !self.toggle_hold_lights {
            return lighting;
        }
        Some(lighting.unwrap_or(LayerLighting::OFF).with_marked(held))
    }

    /// Keymap file format version: only this one is accepted (never released, so no compatibility
    /// with old versions).
    pub const VERSION: u32 = 6;

    /// Full validation.
    pub fn validate(&self) -> Result<(), Error> {
        if self.version != Self::VERSION {
            return Err(Error::UnsupportedVersion);
        }
        if let Some(l) = &self.lighting {
            l.validate()?;
        }
        for layer in &self.layers {
            if let Some(l) = &layer.lighting {
                l.validate()?;
            }
        }
        let indices: HashSet<u8> = self.controls.iter().map(|c| c.index).collect();
        if self.controls.len() != 6 || indices != (0..6).collect() {
            return Err(Error::InvalidControls);
        }
        if self
            .controls
            .iter()
            .any(|c| !c.inherited_gestures.is_empty())
        {
            return Err(Error::InvalidInheritedGestures);
        }
        let layer_ids: HashSet<u8> = self.layers.iter().map(|l| l.id).collect();
        let layers_ok = layer_ids.len() == self.layers.len()
            && self.layers.iter().all(|layer| {
                let ids: HashSet<u8> = layer.controls.iter().map(|c| c.index).collect();
                (1..=3).contains(&layer.id)
                    && ids.len() == layer.controls.len()
                    && ids.iter().all(|i| *i < 6)
            });
        if !layers_ok {
            return Err(Error::InvalidLayer);
        }
        let (d, l) = (self.double_press_window, self.long_press_threshold);
        if !d.is_finite()
            || !l.is_finite()
            || !(0.15..=0.5).contains(&d)
            || !(0.3..=2.0).contains(&l)
            || l <= d
        {
            return Err(Error::InvalidTiming);
        }
        let ids: HashSet<&str> = self.action_library.iter().map(|i| i.id.as_str()).collect();
        if ids.len() != self.action_library.len() {
            return Err(Error::DuplicateLibraryEntry);
        }
        let mut slots = HashSet::new();
        for item in &self.action_library {
            item.validate()?;
            if !slots.insert((item.is_macro(), item.slot)) {
                return Err(Error::DuplicateLibraryEntry);
            }
        }
        let halo_ids: HashSet<&str> = self.halos.iter().map(|h| h.id.as_str()).collect();
        if halo_ids.len() != self.halos.len() {
            return Err(Error::InvalidHalo);
        }
        for halo in &self.halos {
            halo.validate()?;
            for option in &halo.options {
                if let HostAction::Halo(id) = &option.action {
                    if !halo_ids.contains(id.as_str()) {
                        return Err(Error::MissingHalo);
                    }
                }
            }
        }
        for control in self.all_controls() {
            let press = control.effective_press();
            let double = control.effective_double_press();
            let long = control.effective_long_press();
            if let HostAction::MomentaryLayer(target) = press {
                if control.index >= 4 || !(1..=3).contains(&target) {
                    return Err(Error::InvalidLayerAction);
                }
            }
            if matches!(double, Some(HostAction::MomentaryLayer(_))) {
                return Err(Error::InvalidLayerAction);
            }
            if let Some(HostAction::MomentaryLayer(target)) = long {
                if control.index >= 4 || !(1..=3).contains(&target) {
                    return Err(Error::InvalidLayerAction);
                }
            }
            // TG / TO / OSL are one-off triggers, so any gesture works; a turn triggers once per
            // notch, so switching layers there makes no sense.
            if control.index >= 4 && press.is_layer_switch() {
                return Err(Error::InvalidLayerAction);
            }
            if !(2..=20).contains(&control.press_tap_count)
                || !(2..=20).contains(&control.double_press_tap_count)
            {
                return Err(Error::InvalidPressTapCount);
            }
            // A turn only sends press events and every notch is a trigger, so toggle hold makes no
            // sense; reject all three gestures.
            if control.index >= 4
                && [
                    control.press_behavior,
                    control.double_press_behavior,
                    control.long_press_behavior,
                ]
                .contains(&LongPressBehavior::Toggle)
            {
                return Err(Error::ToggleOnRotation);
            }
            if control.double_press_behavior == LongPressBehavior::Hold {
                return Err(Error::InvalidDoublePressBehavior);
            }
            if !(2..=20).contains(&control.long_press_tap_count) {
                return Err(Error::InvalidLongPressTapCount);
            }
            if control.index >= 4
                && (double.is_some()
                    || long.is_some()
                    || control.long_press_behavior != LongPressBehavior::Hold)
            {
                return Err(Error::UnsupportedGesture);
            }
            for action in [Some(press), double, long].into_iter().flatten() {
                let resolved = self.resolve(&action).ok_or(Error::MissingLibraryAction)?;
                resolved.validate()?;
                if let HostAction::Halo(id) = &resolved {
                    if !halo_ids.contains(id.as_str()) {
                        return Err(Error::MissingHalo);
                    }
                }
            }
            validate_entries(&control.press)?;
            if let Some(entries) = &control.double_press {
                validate_entries(entries)?;
            }
            if let Some(entries) = &control.long_press {
                validate_entries(entries)?;
            }
        }
        // Separate inheritance can end up combining MO + double press; cover the active
        // combinations of all three additional layers.
        for mask in 0u8..8 {
            let active: Vec<u8> = (1..=3u8).filter(|l| mask & (1 << (l - 1)) != 0).collect();
            for index in 0..4u8 {
                if let Some(control) = self.resolved_control(index, &active) {
                    if control.effective_press().is_momentary_layer()
                        && control.effective_double_press().is_some()
                    {
                        return Err(Error::InvalidLayerAction);
                    }
                }
            }
        }
        Ok(())
    }

    /// Look up a halo menu by id.
    pub fn halo(&self, id: &str) -> Option<&Halo> {
        self.halos.iter().find(|h| h.id == id)
    }

    /// Resolve only one level of reference; an invalid target or nested reference returns `None`,
    /// and [`validate`](Self::validate) gives the specific error.
    pub fn resolve(&self, action: &HostAction) -> Option<HostAction> {
        match action {
            HostAction::Library(id) => {
                let item = self.action_library.iter().find(|i| &i.id == id)?;
                match item.action {
                    HostAction::Application(_) | HostAction::Macro(_) => Some(item.action.clone()),
                    _ => None,
                }
            }
            other => Some(other.clone()),
        }
    }

    /// Look up exactly one layer's control record; returns `None` when missing, so an inherited
    /// action is not mistaken for an override.
    pub fn control(&self, index: u8, layer: u8) -> Option<&ControlActionMap> {
        if layer == 0 {
            return self.controls.iter().find(|c| c.index == index);
        }
        self.layers
            .iter()
            .find(|l| l.id == layer)?
            .controls
            .iter()
            .find(|c| c.index == index)
    }

    /// Stack layers one by one from the base layer up; an action is inherited together with that
    /// gesture's output settings.
    pub fn resolved_control(&self, index: u8, active_layers: &[u8]) -> Option<ControlActionMap> {
        let mut result = self.control(index, 0)?.clone();
        let mut layers: Vec<u8> = active_layers
            .iter()
            .copied()
            .filter(|l| (1..=3).contains(l))
            .collect();
        layers.sort_unstable();
        layers.dedup();
        for layer in layers {
            let Some(overlay) = self.control(index, layer) else {
                continue;
            };
            if !overlay.inherited_gestures.contains(&ControlGesture::Press) {
                result.press = overlay.press.clone();
                result.press_action = overlay.press_action.clone();
                result.press_behavior = overlay.press_behavior;
                result.press_tap_count = overlay.press_tap_count;
            }
            if !overlay
                .inherited_gestures
                .contains(&ControlGesture::DoublePress)
            {
                result.double_press = overlay.double_press.clone();
                result.double_press_action = overlay.double_press_action.clone();
                result.double_press_behavior = overlay.double_press_behavior;
                result.double_press_tap_count = overlay.double_press_tap_count;
            }
            if !overlay
                .inherited_gestures
                .contains(&ControlGesture::LongPress)
            {
                result.long_press = overlay.long_press.clone();
                result.long_press_action = overlay.long_press_action.clone();
                result.long_press_behavior = overlay.long_press_behavior;
                result.long_press_tap_count = overlay.long_press_tap_count;
            }
        }
        result.inherited_gestures.clear();
        Some(result)
    }

    /// Import from JSON: limit the size first, then check the version, then decode and validate.
    pub fn from_json(bytes: &[u8]) -> Result<HostKeymap, Error> {
        HostKeymap::from_value(parse_size_limited(bytes)?)
    }

    fn from_value(value: serde_json::Value) -> Result<HostKeymap, Error> {
        // Actions from newer versions may not decode; report the incompatible version first, so it
        // is not misreported as a corrupt config.
        let version = value
            .get("version")
            .and_then(serde_json::Value::as_u64)
            .ok_or(Error::UnsupportedVersion)?;
        if version != u64::from(Self::VERSION) {
            return Err(Error::UnsupportedVersion);
        }
        // Check the number of lights in backlight records on the raw JSON first, so the error is
        // the translated InvalidLightingCount rather than serde's English one.
        let lighting_records = std::iter::once(value.get("lighting")).chain(
            value
                .get("layers")
                .and_then(serde_json::Value::as_array)
                .into_iter()
                .flatten()
                .map(|l| l.get("lighting")),
        );
        for record in lighting_records.flatten() {
            if record.is_null() {
                continue;
            }
            let n = record
                .get("lights")
                .and_then(serde_json::Value::as_array)
                .map_or(0, Vec::len);
            if n != 4 {
                return Err(Error::InvalidLightingCount);
            }
        }
        let wire: Wire = serde_json::from_value(value)?;
        let map = HostKeymap {
            version: wire.version,
            controls: wire.controls,
            action_library: wire.action_library,
            layers: wire.layers,
            halos: wire.halos,
            lighting: wire.lighting,
            toggle_hold_lights: wire.toggle_hold_lights,
            double_press_window: wire.double_press_window,
            long_press_threshold: wire.long_press_threshold,
        };
        map.validate()?;
        Ok(map)
    }

    /// Export JSON: validate first; an empty layer list or action library is not written.
    pub fn to_json(&self) -> Result<Vec<u8>, Error> {
        self.validate()?;
        Ok(serde_json::to_vec(&Wire::from(self.clone()))?)
    }
}

/// Parse keymap or config JSON with size limits: a file over [`HostKeymap::MAX_FILE_BYTES`] is not
/// parsed; content over [`HostKeymap::MAX_JSON_BYTES`] is rejected. Content is measured as written
/// compactly, so the same content gives the same result whether it is stored compactly or indented.
pub(crate) fn parse_size_limited(bytes: &[u8]) -> Result<serde_json::Value, Error> {
    if bytes.len() > HostKeymap::MAX_FILE_BYTES {
        return Err(Error::TooLarge);
    }
    let value: serde_json::Value = serde_json::from_slice(bytes)?;
    if serde_json::to_vec(&value)?.len() > HostKeymap::MAX_JSON_BYTES {
        return Err(Error::TooLarge);
    }
    Ok(value)
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Wire {
    version: u32,
    controls: Vec<ControlActionMap>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    layers: Vec<HostLayer>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    action_library: Vec<NamedHostAction>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    halos: Vec<Halo>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    lighting: Option<LayerLighting>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    toggle_hold_lights: bool,
    double_press_window: f64,
    long_press_threshold: f64,
}

impl From<HostKeymap> for Wire {
    fn from(m: HostKeymap) -> Self {
        Wire {
            version: m.version,
            controls: m.controls,
            layers: m.layers,
            action_library: m.action_library,
            halos: m.halos,
            lighting: m.lighting,
            toggle_hold_lights: m.toggle_hold_lights,
            double_press_window: m.double_press_window,
            long_press_threshold: m.long_press_threshold,
        }
    }
}

impl Serialize for HostKeymap {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.validate().map_err(serde::ser::Error::custom)?;
        Wire::from(self.clone()).serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for HostKeymap {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = serde_json::Value::deserialize(deserializer)?;
        HostKeymap::from_value(value).map_err(D::Error::custom)
    }
}
