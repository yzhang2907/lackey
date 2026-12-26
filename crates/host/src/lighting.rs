//! Per-layer backlight: the effects of the four lights on each layer, and the mapping to the
//! device's light record.

use lackey_proto::{IndicatorLight, Lighting};
use serde::{Deserialize, Serialize};

use crate::Error;

/// Light effect, corresponding to the device's `kind` 0 / 1 / 2.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LightMode {
    Off,
    Solid,
    Breathe,
}

impl LightMode {
    pub const fn kind(self) -> u8 {
        match self {
            LightMode::Off => 0,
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

impl LightEffect {
    pub const OFF: LightEffect = LightEffect {
        mode: LightMode::Off,
        brightness: 0,
    };

    /// The effect that marks a toggle hold: solid at full brightness, or breathing where the light
    /// is solid already, so the change can always be seen.
    const fn marked(self) -> LightEffect {
        LightEffect {
            mode: match self.mode {
                LightMode::Solid => LightMode::Breathe,
                LightMode::Off | LightMode::Breathe => LightMode::Solid,
            },
            brightness: LayerLighting::MAX_BRIGHTNESS,
        }
    }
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
    pub const OFF: LayerLighting = LayerLighting {
        lights: [LightEffect::OFF; 4],
    };

    /// These lights with those of the given controls marked. Lights and the controls that can be
    /// held have the same indices.
    pub fn with_marked(mut self, controls: impl IntoIterator<Item = u8>) -> LayerLighting {
        for index in controls {
            if let Some(light) = self.lights.get_mut(usize::from(index)) {
                *light = light.marked();
            }
        }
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
            let lit = effect.mode != LightMode::Off;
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
