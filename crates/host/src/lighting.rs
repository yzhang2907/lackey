//! Per-layer backlight: the effects of the four lights on each layer, and the mapping to the
//! device's light record.

use lackey_proto::{IndicatorLight, Lighting};
use serde::{Deserialize, Serialize};

use crate::Error;

/// What a light does. The first three are the device's `kind` 0 / 1 / 2; the others are triggers:
/// the light is solid while the trigger is active, and off otherwise.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LightMode {
    Off,
    Solid,
    Breathe,
    /// Lit while the control is pressed.
    Press,
    /// Lit while a toggle hold of the control is on.
    ToggleHold,
    /// Lit while the knob is turning, whichever light this is.
    Turn,
}

impl LightMode {
    /// The device's `kind`; a trigger that has not been resolved counts as off.
    pub const fn kind(self) -> u8 {
        match self {
            LightMode::Off | LightMode::Press | LightMode::ToggleHold | LightMode::Turn => 0,
            LightMode::Solid => 1,
            LightMode::Breathe => 2,
        }
    }
}

/// One light: effect + brightness 0–20.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct LightEffect {
    pub mode: LightMode,
    pub brightness: u8,
}

/// The four lights of a layer: key 1, key 2, key 3, knob.
///
/// Deserialization first accepts an array of any length, and the length is checked in
/// [`LayerLighting::validate`], so the error is our translated one rather than serde's English one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "LayerLightingWire", into = "LayerLightingWire")]
pub struct LayerLighting {
    pub lights: [LightEffect; 4],
}

#[derive(Serialize, Deserialize)]
struct LayerLightingWire {
    lights: Vec<LightEffect>,
}

impl TryFrom<LayerLightingWire> for LayerLighting {
    type Error = Error;
    fn try_from(w: LayerLightingWire) -> Result<LayerLighting, Error> {
        let lights: [LightEffect; 4] = w
            .lights
            .try_into()
            .map_err(|_| Error::InvalidLightingCount)?;
        Ok(LayerLighting { lights })
    }
}

impl From<LayerLighting> for LayerLightingWire {
    fn from(l: LayerLighting) -> LayerLightingWire {
        LayerLightingWire {
            lights: l.lights.to_vec(),
        }
    }
}

impl LayerLighting {
    pub const MAX_BRIGHTNESS: u8 = 20;
    /// The device has a record for the light of key 1, but on the AU05 it never lights.
    pub const UNLIT: usize = 0;

    /// These lights with every trigger replaced by what it shows now: solid if the light's control
    /// is in the given set, or for `Turn` if the knob is turning, else off. Lights and the controls
    /// that have one share their indices. [`Self::UNLIT`] is always off, so that nothing is written
    /// for a change that cannot be seen: a write restarts the effects of the other lights.
    pub fn resolve(mut self, pressed: &[u8], toggle_held: &[u8], turning: bool) -> LayerLighting {
        for (index, light) in (0u8..).zip(self.lights.iter_mut()) {
            let on = match light.mode {
                LightMode::Off | LightMode::Solid | LightMode::Breathe => continue,
                LightMode::Press => pressed.contains(&index),
                LightMode::ToggleHold => toggle_held.contains(&index),
                LightMode::Turn => turning,
            };
            light.mode = if on { LightMode::Solid } else { LightMode::Off };
        }
        self.lights[Self::UNLIT].mode = LightMode::Off;
        self
    }

    pub fn validate(&self) -> Result<(), Error> {
        if self
            .lights
            .iter()
            .any(|l| l.brightness > Self::MAX_BRIGHTNESS)
        {
            return Err(Error::InvalidLighting);
        }
        Ok(())
    }

    /// How long the effect shows in working mode; 255 is roughly always on (measured 2026-10-18;
    /// vibed uses the same value).
    pub const PERSISTENT_WORK_TIME: u8 = 255;

    /// Apply to the device's current record: change `kind`, both brightness fields and the work
    /// time (lights that are on get 255 so they stay on), while all-on brightness and breathe
    /// parameters keep their current values; the global mode switches to 2 (working), otherwise
    /// per-light settings do not show.
    pub fn device_lighting(&self, current: &Lighting) -> Lighting {
        let mut out = current.clone();
        for (slot, effect) in out.lights.iter_mut().zip(self.lights.iter()) {
            let lit = effect.mode.kind() != 0;
            *slot = IndicatorLight {
                kind: effect.mode.kind(),
                work_time: if lit {
                    Self::PERSISTENT_WORK_TIME
                } else {
                    slot.work_time
                },
                breathe_level: slot.breathe_level,
                breathe_brightness: effect.brightness,
                always_on_brightness: effect.brightness,
            };
        }
        // Leave the global mode alone: it is the master switch on the Lights page, and the
        // runtime writes the per-layer backlight only when it is "working".
        out
    }
}
