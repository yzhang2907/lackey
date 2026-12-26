//! The AU05's six physical controls and their numbers in the key table.
//!
//! [CONFIRMED] How index 0–5 correspond to the controls, and the factory keycodes; index 6 and 7
//! exist but are unused.

use crate::Error;
use lackey_i18n::tr;

/// A physical control. `as u8` gives the key table index.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub enum Control {
    /// Key 1 (top).
    Key1 = 0,
    /// Key 2 (middle).
    Key2 = 1,
    /// Key 3 (bottom).
    Key3 = 2,
    /// Knob press.
    KnobPress = 3,
    /// Knob → turned right (clockwise).
    KnobRight = 4,
    /// Knob ← turned left (counterclockwise).
    KnobLeft = 5,
}

impl Control {
    /// All six controls, in index order.
    pub const ALL: [Control; 6] = [
        Control::Key1,
        Control::Key2,
        Control::Key3,
        Control::KnobPress,
        Control::KnobRight,
        Control::KnobLeft,
    ];

    /// Factory keycode (type 0x02). Key 1's `0x01` is ErrorRollOver, equivalent to an invalid code.
    pub const FACTORY_CODES: [u8; 6] = [0x01, 0x28, 0x29, 0x46, 0x4F, 0x2A];

    /// Key table index.
    pub const fn index(self) -> u8 {
        self as u8
    }

    /// Get the control from an index; 6 and 7 are not usable controls.
    pub const fn from_index(index: u8) -> Result<Control, Error> {
        Ok(match index {
            0 => Control::Key1,
            1 => Control::Key2,
            2 => Control::Key3,
            3 => Control::KnobPress,
            4 => Control::KnobRight,
            5 => Control::KnobLeft,
            _ => return Err(Error::InvalidControl),
        })
    }

    /// Factory keycode.
    pub const fn factory_code(self) -> u8 {
        Self::FACTORY_CODES[self as usize]
    }

    /// Whether this is a knob turn: turning only produces 0–10 ms pulses and has no notion of
    /// "holding".
    pub const fn is_rotation(self) -> bool {
        matches!(self, Control::KnobRight | Control::KnobLeft)
    }

    /// Display name of the control with this index; an unknown index is shown as a number.
    pub fn name_of(index: u8) -> String {
        Control::from_index(index).map_or_else(
            |_| tr!("控件 {index}", "Control {index}", "コントロール {index}"),
            Control::name,
        )
    }

    /// Display name, in the current language and with the same words as the settings window.
    pub fn name(self) -> String {
        match self {
            Control::Key1 => tr!("顶部按键", "Top key", "上のキー"),
            Control::Key2 => tr!("中间按键", "Middle key", "中のキー"),
            Control::Key3 => tr!("底部按键", "Bottom key", "下のキー"),
            Control::KnobPress => tr!("旋钮按下", "Knob press", "ノブ押し込み"),
            Control::KnobRight => tr!("右旋", "Turn right", "右回し"),
            Control::KnobLeft => tr!("左旋", "Turn left", "左回し"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn index_round_trip_and_factory_codes() {
        for (i, control) in Control::ALL.iter().enumerate() {
            assert_eq!(control.index() as usize, i);
            assert_eq!(Control::from_index(i as u8), Ok(*control));
            assert_eq!(control.factory_code(), Control::FACTORY_CODES[i]);
        }
        assert_eq!(Control::from_index(6), Err(Error::InvalidControl));
        assert_eq!(Control::from_index(255), Err(Error::InvalidControl));
        assert_eq!(Control::name_of(0), "Top key");
        assert_eq!(Control::name_of(0xFE), "Control 254");
        assert!(Control::KnobRight.is_rotation());
        assert!(!Control::KnobPress.is_rotation());
    }
}
