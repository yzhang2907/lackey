//! Named configs that can be exported / imported. Version 2 embeds [`HostKeymap`]; version 1 has
//! only six single keycodes and is migrated on import.

use lackey_i18n::tr;
use serde::{Deserialize, Serialize};

use crate::action::{is_uuid, KeyEntry};
use crate::keymap::parse_size_limited;
use crate::{Error, HostKeymap};

/// A named config.
#[derive(Debug, Clone, PartialEq)]
pub struct HostProfile {
    /// UUID string.
    pub id: String,
    /// Display name, 1–80 characters.
    pub name: String,
    pub keymap: HostKeymap,
}

impl HostProfile {
    /// Version currently written.
    pub const VERSION: u32 = 2;

    /// Validate the name and keymap.
    pub fn validate(&self) -> Result<(), Error> {
        if !is_uuid(&self.id) {
            return Err(Error::Json(tr!(
                "键位的 ID 不是 UUID",
                "the keymap ID is not a UUID",
                "キーマップの ID が UUID ではありません"
            )));
        }
        if self.name.trim().is_empty() || self.name.chars().count() > 80 {
            return Err(Error::InvalidName);
        }
        self.keymap.validate()
    }

    /// Import from JSON (including version 1 migration), with the same size limits as the keymap.
    pub fn from_json(bytes: &[u8]) -> Result<HostProfile, Error> {
        let wire: Wire = serde_json::from_value(parse_size_limited(bytes)?)?;
        let keymap = match wire.version {
            // The old version records only six single keys; migration keeps the identifier and name
            // and does not add gestures on its own.
            1 => {
                let codes = wire.codes.ok_or(Error::UnsupportedVersion)?;
                let bindings: Vec<(u8, Vec<KeyEntry>)> = codes
                    .iter()
                    .enumerate()
                    .map(|(i, c)| (i as u8, vec![KeyEntry::new(*c)]))
                    .collect();
                HostKeymap::from_device_bindings(&bindings)?
            }
            2 => wire.keymap.ok_or(Error::UnsupportedVersion)?,
            _ => return Err(Error::UnsupportedVersion),
        };
        let profile = HostProfile {
            id: wire.id,
            name: wire.name,
            keymap,
        };
        profile.validate()?;
        Ok(profile)
    }

    /// Export JSON, always as version 2.
    pub fn to_json(&self) -> Result<Vec<u8>, Error> {
        self.validate()?;
        Ok(serde_json::to_vec(&Wire {
            id: self.id.clone(),
            version: Self::VERSION,
            name: self.name.clone(),
            keymap: Some(self.keymap.clone()),
            codes: None,
        })?)
    }
}

#[derive(Serialize, Deserialize)]
struct Wire {
    id: String,
    version: u32,
    name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    keymap: Option<HostKeymap>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    codes: Option<Vec<u8>>,
}
