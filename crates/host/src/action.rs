//! Host actions: keyboard entries, switching apps, macros, library references, layer switches (MO /
//! TG / TO / OSL).
//!
//! The JSON encoding keeps Swift Codable's externally tagged form: `{"keyboard": {"_0": [...]}}`.

use serde::{Deserialize, Serialize};

use crate::Error;

/// A keyboard entry; `type` is the device-side type byte. Host actions currently accept only the
/// keyboard page `0x02`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct KeyEntry {
    /// Entry type; defaults to the keyboard page.
    #[serde(rename = "type", default = "KeyEntry::default_kind")]
    pub kind: u8,
    /// HID usage ID; `0` means no action.
    pub code: u8,
}

impl KeyEntry {
    const fn default_kind() -> u8 {
        0x02
    }

    /// A keyboard page entry.
    pub const fn new(code: u8) -> KeyEntry {
        KeyEntry { kind: 0x02, code }
    }

    /// Whether this is a modifier, `0xE0`–`0xE7`.
    pub const fn is_modifier(self) -> bool {
        self.kind == 0x02 && matches!(self.code, 0xE0..=0xE7)
    }

    /// A mouse page entry (type `0x07`).
    pub const fn mouse(code: lackey_proto::MouseCode) -> KeyEntry {
        KeyEntry {
            kind: 0x07,
            code: code.code(),
        }
    }

    /// Interpretation of a mouse page entry; `None` for the keyboard page.
    pub const fn mouse_code(self) -> Option<lackey_proto::MouseCode> {
        if self.kind == 0x07 {
            lackey_proto::MouseCode::from_code(self.code)
        } else {
            None
        }
    }
}

/// Maximum number of keyboard entries in one action.
pub const MAX_KEY_ENTRIES: usize = 24;

/// Validate a set of entries: the keyboard page accepts only keycodes confirmed to work, the mouse
/// page only buttons 1–5 and the wheel; empty is allowed.
///
/// Mouse page entries are a lackey extension to the olanzi format: the device's own table can
/// store them, and on the host side the injector carries them out.
pub fn validate_entries(entries: &[KeyEntry]) -> Result<(), Error> {
    if entries.len() > MAX_KEY_ENTRIES {
        return Err(Error::TooManyKeyEntries);
    }
    for entry in entries {
        let ok = match entry.kind {
            0x02 => lackey_proto::keyconfig::is_allowed_keyboard_code(entry.code),
            0x07 => lackey_proto::MouseCode::from_code(entry.code).is_some(),
            _ => false,
        };
        if !ok {
            return Err(Error::UnsupportedKeyEntry(entry.kind, entry.code));
        }
    }
    Ok(())
}

/// Target app to switch to / launch. The platform adapter decides whether to look it up by bundle,
/// path or name.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApplicationTarget {
    /// macOS bundle ID; may be empty on other platforms.
    pub bundle_identifier: String,
    /// Path to the executable or .app; may be empty.
    pub path: String,
    /// Display name.
    pub name: String,
}

impl ApplicationTarget {
    /// The name is non-empty and at most 200 characters, at least one of path and identifier is
    /// non-empty, and there is no NUL.
    pub fn validate(&self) -> Result<(), Error> {
        let name_ok = !self.name.trim().is_empty() && self.name.chars().count() <= 200;
        let sizes_ok = self.bundle_identifier.len() <= 255 && self.path.len() <= 4096;
        let locator_ok = !self.bundle_identifier.is_empty() || !self.path.is_empty();
        let no_nul = ![&self.bundle_identifier, &self.path, &self.name]
            .iter()
            .any(|s| s.contains('\0'));
        if name_ok && sizes_ok && locator_ok && no_nul {
            Ok(())
        } else {
            Err(Error::InvalidApplication)
        }
    }
}

#[derive(Serialize, Deserialize)]
struct Arg<T> {
    #[serde(rename = "_0")]
    value: T,
}

/// One step of a macro.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(from = "MacroStepWire", into = "MacroStepWire")]
pub enum MacroStep {
    /// Tap a set of keys.
    Keyboard(Vec<KeyEntry>),
    /// Switch to an app.
    Application(ApplicationTarget),
    /// Seconds to wait.
    Delay(f64),
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
enum MacroStepWire {
    Keyboard(Arg<Vec<KeyEntry>>),
    Application(Arg<ApplicationTarget>),
    Delay(Arg<f64>),
}

impl From<MacroStepWire> for MacroStep {
    fn from(w: MacroStepWire) -> Self {
        match w {
            MacroStepWire::Keyboard(a) => MacroStep::Keyboard(a.value),
            MacroStepWire::Application(a) => MacroStep::Application(a.value),
            MacroStepWire::Delay(a) => MacroStep::Delay(a.value),
        }
    }
}

impl From<MacroStep> for MacroStepWire {
    fn from(s: MacroStep) -> Self {
        match s {
            MacroStep::Keyboard(v) => MacroStepWire::Keyboard(Arg { value: v }),
            MacroStep::Application(v) => MacroStepWire::Application(Arg { value: v }),
            MacroStep::Delay(v) => MacroStepWire::Delay(Arg { value: v }),
        }
    }
}

/// Relative pointer movement (pixels). A lackey extension that olanzi does not recognize.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PointerDelta {
    pub dx: i32,
    pub dy: i32,
}

impl PointerDelta {
    /// Upper limit on the absolute value of a single movement.
    pub const MAX_STEP: i32 = 1000;
}

/// Wheel notches, in screen coordinates: positive `dy` is down, positive `dx` is right. A lackey
/// extension that olanzi does not recognize.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ScrollDelta {
    pub dx: i32,
    pub dy: i32,
}

impl ScrollDelta {
    /// Upper limit on the absolute number of notches per trigger.
    pub const MAX_STEP: i32 = 10;
}

/// An action that can be bound to a control.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(from = "HostActionWire", into = "HostActionWire")]
pub enum HostAction {
    /// Keyboard entries (may be a combo); may also contain mouse page entries.
    Keyboard(Vec<KeyEntry>),
    /// Switch to / launch an app.
    Application(ApplicationTarget),
    /// A sequential macro.
    Macro(Vec<MacroStep>),
    /// Reference to an item in the action library (UUID string).
    Library(String),
    /// Activate Layer 1–3 while held.
    MomentaryLayer(u8),
    /// Turn Layer 1–3 on / off; stays after release (QMK `TG`). A lackey extension, config
    /// version 6.
    ToggleLayer(u8),
    /// Leave only Layer 0–3 locked; `0` = back to the base layer (QMK `TO`). A lackey extension,
    /// config version 6.
    ToLayer(u8),
    /// The next key press or the next run of knob turning uses Layer 1–3 (QMK `OSL`). A lackey
    /// extension, config version 6.
    OneShotLayer(u8),
    /// Move the pointer by the given pixels on each trigger; once per knob notch. A lackey
    /// extension, config version 6.
    PointerMove(PointerDelta),
    /// Scroll the given number of notches at once on each trigger; once per knob notch. A lackey
    /// extension, config version 6.
    Scroll(ScrollDelta),
    /// Open a halo menu (references the config's `halos` by id). A lackey extension, config
    /// version 6.
    Halo(String),
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
enum HostActionWire {
    Keyboard(Arg<Vec<KeyEntry>>),
    Application(Arg<ApplicationTarget>),
    Macro(Arg<Vec<MacroStep>>),
    Library(Arg<String>),
    MomentaryLayer(Arg<u8>),
    ToggleLayer(Arg<u8>),
    ToLayer(Arg<u8>),
    OneShotLayer(Arg<u8>),
    PointerMove(Arg<PointerDelta>),
    Scroll(Arg<ScrollDelta>),
    Halo(Arg<String>),
}

impl From<HostActionWire> for HostAction {
    fn from(w: HostActionWire) -> Self {
        match w {
            HostActionWire::Keyboard(a) => HostAction::Keyboard(a.value),
            HostActionWire::Application(a) => HostAction::Application(a.value),
            HostActionWire::Macro(a) => HostAction::Macro(a.value),
            HostActionWire::Library(a) => HostAction::Library(a.value),
            HostActionWire::MomentaryLayer(a) => HostAction::MomentaryLayer(a.value),
            HostActionWire::ToggleLayer(a) => HostAction::ToggleLayer(a.value),
            HostActionWire::ToLayer(a) => HostAction::ToLayer(a.value),
            HostActionWire::OneShotLayer(a) => HostAction::OneShotLayer(a.value),
            HostActionWire::PointerMove(a) => HostAction::PointerMove(a.value),
            HostActionWire::Scroll(a) => HostAction::Scroll(a.value),
            HostActionWire::Halo(a) => HostAction::Halo(a.value),
        }
    }
}

impl From<HostAction> for HostActionWire {
    fn from(a: HostAction) -> Self {
        match a {
            HostAction::Keyboard(v) => HostActionWire::Keyboard(Arg { value: v }),
            HostAction::Application(v) => HostActionWire::Application(Arg { value: v }),
            HostAction::Macro(v) => HostActionWire::Macro(Arg { value: v }),
            HostAction::Library(v) => HostActionWire::Library(Arg { value: v }),
            HostAction::MomentaryLayer(v) => HostActionWire::MomentaryLayer(Arg { value: v }),
            HostAction::ToggleLayer(v) => HostActionWire::ToggleLayer(Arg { value: v }),
            HostAction::ToLayer(v) => HostActionWire::ToLayer(Arg { value: v }),
            HostAction::OneShotLayer(v) => HostActionWire::OneShotLayer(Arg { value: v }),
            HostAction::PointerMove(v) => HostActionWire::PointerMove(Arg { value: v }),
            HostAction::Scroll(v) => HostActionWire::Scroll(Arg { value: v }),
            HostAction::Halo(v) => HostActionWire::Halo(Arg { value: v }),
        }
    }
}

impl HostAction {
    /// Validate the action itself; the target of a library reference is validated by the config as
    /// a whole.
    pub fn validate(&self) -> Result<(), Error> {
        match self {
            HostAction::Library(_) => Ok(()),
            HostAction::Halo(id) => {
                if id.trim().is_empty() || id.chars().count() > 80 {
                    Err(Error::InvalidHalo)
                } else {
                    Ok(())
                }
            }
            HostAction::PointerMove(delta) => {
                if delta.dx.abs() <= PointerDelta::MAX_STEP
                    && delta.dy.abs() <= PointerDelta::MAX_STEP
                    && (delta.dx, delta.dy) != (0, 0)
                {
                    Ok(())
                } else {
                    Err(Error::InvalidPointerDelta)
                }
            }
            HostAction::Scroll(delta) => {
                if delta.dx.abs() <= ScrollDelta::MAX_STEP
                    && delta.dy.abs() <= ScrollDelta::MAX_STEP
                    && (delta.dx, delta.dy) != (0, 0)
                {
                    Ok(())
                } else {
                    Err(Error::InvalidScrollDelta)
                }
            }
            HostAction::MomentaryLayer(layer) => {
                if (1..=3).contains(layer) {
                    Ok(())
                } else {
                    Err(Error::InvalidLayer)
                }
            }
            HostAction::ToggleLayer(layer) | HostAction::OneShotLayer(layer) => {
                if (1..=3).contains(layer) {
                    Ok(())
                } else {
                    Err(Error::InvalidLayerAction)
                }
            }
            HostAction::ToLayer(layer) => {
                if *layer <= 3 {
                    Ok(())
                } else {
                    Err(Error::InvalidLayerAction)
                }
            }
            HostAction::Keyboard(entries) => validate_entries(entries),
            HostAction::Application(target) => target.validate(),
            HostAction::Macro(steps) => {
                if !(1..=32).contains(&steps.len()) {
                    return Err(Error::InvalidStepCount);
                }
                for step in steps {
                    match step {
                        MacroStep::Keyboard(entries) => validate_entries(entries)?,
                        MacroStep::Application(target) => target.validate()?,
                        MacroStep::Delay(seconds) => {
                            if !seconds.is_finite() || !(0.05..=10.0).contains(seconds) {
                                return Err(Error::InvalidDelay);
                            }
                        }
                    }
                }
                Ok(())
            }
        }
    }

    /// Whether this is a momentary layer switch.
    pub const fn is_momentary_layer(&self) -> bool {
        matches!(self, HostAction::MomentaryLayer(_))
    }

    /// Whether this is any kind of layer switch (MO / TG / TO / OSL).
    pub const fn is_layer_switch(&self) -> bool {
        matches!(
            self,
            HostAction::MomentaryLayer(_)
                | HostAction::ToggleLayer(_)
                | HostAction::ToLayer(_)
                | HostAction::OneShotLayer(_)
        )
    }
}

/// An item in the action library; controls bind to it by UUID, so renaming it or changing its
/// content does not affect bindings.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NamedHostAction {
    /// UUID string (8-4-4-4-12).
    pub id: String,
    /// Display name.
    pub name: String,
    /// Number among actions of the same kind, 0–15.
    pub slot: u8,
    /// Must be an app or a macro.
    pub action: HostAction,
}

/// Loose UUID format check: 36 characters, four hyphens in the right places, the rest hexadecimal.
pub fn is_uuid(text: &str) -> bool {
    let bytes = text.as_bytes();
    bytes.len() == 36
        && bytes.iter().enumerate().all(|(i, b)| match i {
            8 | 13 | 18 | 23 => *b == b'-',
            _ => b.is_ascii_hexdigit(),
        })
}

impl NamedHostAction {
    /// Whether this is a macro (otherwise an app).
    pub const fn is_macro(&self) -> bool {
        matches!(self.action, HostAction::Macro(_))
    }

    /// The name is 1–80 characters without NUL, the number is 0–15, the action must be an app or a
    /// macro, and the id must be a UUID.
    pub fn validate(&self) -> Result<(), Error> {
        if self.name.trim().is_empty() || self.name.chars().count() > 80 || self.name.contains('\0')
        {
            return Err(Error::InvalidLibraryName);
        }
        if self.slot > 15 {
            return Err(Error::InvalidLibrarySlot);
        }
        if !is_uuid(&self.id) {
            return Err(Error::DuplicateLibraryEntry);
        }
        match self.action {
            HostAction::Application(_) | HostAction::Macro(_) => self.action.validate(),
            _ => Err(Error::InvalidLibraryAction),
        }
    }
}

/// One option in a halo menu.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HaloOption {
    /// Display text.
    pub label: String,
    /// Action to run when chosen; may be another halo.
    pub action: HostAction,
}

/// A halo menu: at most eight options; turn the knob to select, press it to confirm.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Halo {
    /// Identifier, unique within the config.
    pub id: String,
    /// Display name.
    pub name: String,
    pub options: Vec<HaloOption>,
}

impl Halo {
    /// Maximum number of options per halo.
    pub const MAX_OPTIONS: usize = 8;

    /// The identifier and name are non-empty and at most 80 characters; 1–8 options, each with a
    /// valid action that is not a library reference or any layer switch.
    pub fn validate(&self) -> Result<(), Error> {
        let text_ok =
            |t: &str| !t.trim().is_empty() && t.chars().count() <= 80 && !t.contains('\0');
        if !text_ok(&self.id)
            || !text_ok(&self.name)
            || self.options.is_empty()
            || self.options.len() > Self::MAX_OPTIONS
        {
            return Err(Error::InvalidHalo);
        }
        for option in &self.options {
            if !text_ok(&option.label) {
                return Err(Error::InvalidHalo);
            }
            if matches!(option.action, HostAction::Library(_)) || option.action.is_layer_switch() {
                return Err(Error::InvalidHalo);
            }
            option.action.validate()?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn swift_style_json_round_trips() {
        let json = r#"{"keyboard":{"_0":[{"type":2,"code":40},{"code":4}]}}"#;
        let action: HostAction = serde_json::from_str(json).unwrap();
        assert_eq!(
            action,
            HostAction::Keyboard(vec![KeyEntry::new(40), KeyEntry::new(4)])
        );
        let layer: HostAction = serde_json::from_str(r#"{"momentaryLayer":{"_0":2}}"#).unwrap();
        assert_eq!(layer, HostAction::MomentaryLayer(2));
        let macro_json = r#"{"macro":{"_0":[{"delay":{"_0":0.5}},{"application":{"_0":{"bundleIdentifier":"a.b","path":"","name":"A"}}}]}}"#;
        let m: HostAction = serde_json::from_str(macro_json).unwrap();
        assert_eq!(serde_json::to_string(&m).unwrap(), macro_json);
        assert!(serde_json::from_str::<HostAction>(r#"{"futureAction":{"_0":2}}"#).is_err());
        assert_eq!(
            serde_json::to_string(&HostAction::Library("x".into())).unwrap(),
            r#"{"library":{"_0":"x"}}"#
        );
        let mv = HostAction::PointerMove(PointerDelta { dx: 20, dy: -5 });
        let text = serde_json::to_string(&mv).unwrap();
        assert_eq!(text, r#"{"pointerMove":{"_0":{"dx":20,"dy":-5}}}"#);
        assert_eq!(serde_json::from_str::<HostAction>(&text).unwrap(), mv);
        assert!(mv.validate().is_ok());
        assert_eq!(
            HostAction::PointerMove(PointerDelta { dx: 0, dy: 0 }).validate(),
            Err(Error::InvalidPointerDelta)
        );
        assert_eq!(
            HostAction::PointerMove(PointerDelta { dx: 1001, dy: 0 }).validate(),
            Err(Error::InvalidPointerDelta)
        );
    }

    #[test]
    fn scroll_is_whole_notches_up_to_ten_per_trigger() {
        let down = HostAction::Scroll(ScrollDelta { dx: 0, dy: 3 });
        let text = serde_json::to_string(&down).unwrap();
        assert_eq!(text, r#"{"scroll":{"_0":{"dx":0,"dy":3}}}"#);
        assert_eq!(serde_json::from_str::<HostAction>(&text).unwrap(), down);
        assert!(down.validate().is_ok());
        assert!(
            HostAction::Scroll(ScrollDelta { dx: -10, dy: 0 })
                .validate()
                .is_ok()
        );
        for bad in [(0, 0), (0, 11), (-11, 0)] {
            assert_eq!(
                HostAction::Scroll(ScrollDelta {
                    dx: bad.0,
                    dy: bad.1
                })
                .validate(),
                Err(Error::InvalidScrollDelta),
                "{bad:?}"
            );
        }
    }

    #[test]
    fn validation_mirrors_olanzi() {
        assert!(
            HostAction::Keyboard(vec![KeyEntry::new(0)])
                .validate()
                .is_ok()
        );
        assert_eq!(
            HostAction::Keyboard(vec![KeyEntry {
                kind: 3,
                code: 0x28
            }])
            .validate(),
            Err(Error::UnsupportedKeyEntry(3, 0x28))
        );
        assert_eq!(
            HostAction::Keyboard(vec![KeyEntry::new(4); 25]).validate(),
            Err(Error::TooManyKeyEntries)
        );
        assert_eq!(
            HostAction::MomentaryLayer(4).validate(),
            Err(Error::InvalidLayer)
        );
        assert_eq!(
            HostAction::Macro(vec![]).validate(),
            Err(Error::InvalidStepCount)
        );
        assert_eq!(
            HostAction::Macro(vec![MacroStep::Delay(0.01)]).validate(),
            Err(Error::InvalidDelay)
        );
        assert_eq!(
            HostAction::Macro(vec![MacroStep::Delay(f64::NAN)]).validate(),
            Err(Error::InvalidDelay)
        );
        let app = ApplicationTarget {
            bundle_identifier: String::new(),
            path: String::new(),
            name: "x".into(),
        };
        assert_eq!(app.validate(), Err(Error::InvalidApplication));
        let item = NamedHostAction {
            id: "123e4567-e89b-12d3-a456-426614174000".into(),
            name: "Switch".into(),
            slot: 15,
            action: HostAction::Macro(vec![MacroStep::Delay(1.0)]),
        };
        assert!(item.validate().is_ok());
        assert!(item.is_macro());
        let mut bad = item.clone();
        bad.action = HostAction::Keyboard(vec![]);
        assert_eq!(bad.validate(), Err(Error::InvalidLibraryAction));
        bad = item.clone();
        bad.slot = 16;
        assert_eq!(bad.validate(), Err(Error::InvalidLibrarySlot));
        bad = item;
        bad.id = "nope".into();
        assert_eq!(bad.validate(), Err(Error::DuplicateLibraryEntry));
        assert!(is_uuid("123E4567-E89B-12D3-A456-426614174000"));
        assert!(!is_uuid("123e4567e89b12d3a456426614174000"));
    }
}
