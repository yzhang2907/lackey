use core::fmt;

use lackey_i18n::tr;
use lackey_proto::Control;

/// Config validation errors that the UI can show directly; the text follows the current language
/// (the Chinese matches olanzi).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    UnsupportedVersion,
    InvalidControls,
    InvalidLayer,
    InvalidLayerAction,
    /// A layer held on a press shares its control with a double press.
    HeldLayerWithDouble {
        control: u8,
        layer: u8,
    },
    InvalidTiming,
    InvalidLongPressTapCount,
    InvalidPressTapCount,
    /// Backlight brightness out of range.
    InvalidLighting,
    /// The backlight record does not have four lights.
    InvalidLightingCount,
    InvalidDoublePressBehavior,
    /// Toggle hold is set on a knob turn.
    ToggleOnRotation,
    InvalidInheritedGestures,
    UnsupportedGesture,
    InvalidName,
    TooLarge,
    InvalidApplication,
    InvalidStepCount,
    InvalidDelay,
    InvalidLibraryName,
    InvalidLibrarySlot,
    InvalidLibraryAction,
    DuplicateLibraryEntry,
    MissingLibraryAction,
    UnsupportedKeyEntry(u8, u8),
    TooManyKeyEntries,
    InvalidPointerDelta,
    InvalidScrollDelta,
    NotQueueable,
    InvalidHalo,
    MissingHalo,
    Json(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            Error::UnsupportedVersion => tr!(
                "This keymap file was made for a different version of Lackey."
            ),
            Error::InvalidControls => tr!(
                "The keymap must have each of the six controls exactly once."
            ),
            Error::InvalidLayer => tr!(
                "Layers must be numbered 1 to 3 and controls 0 to 5. Each layer can appear only once, and each control only once in a layer."
            ),
            Error::InvalidLayerAction => tr!(
                "Layer actions can only go on keys or the knob press, not on knob turns. \"While held, use layer\" cannot go on a double press. The layer must be 1 to 3, or 0 to 3 for \"Switch to layer\"."
            ),
            Error::HeldLayerWithDouble { control, layer } => {
                let name = Control::name_of(*control);
                tr!(
                    "{name} on layer {layer}: \"While held, use layer\" on Press cannot be combined with a Double action. Clear one of them."
                )
            }
            Error::InvalidTiming => tr!(
                "The double press time must be 0.15 to 0.5 s and the long press time 0.3 to 2 s. The long press time must be the longer one."
            ),
            Error::InvalidInheritedGestures => tr!(
                "Layer 0 cannot use \"Same as layer 0\"."
            ),
            Error::InvalidPressTapCount => tr!(
                "A burst on press or double press must be 2 to 20 times."
            ),
            Error::InvalidLighting => tr!(
                "Light brightness must be between 0 and 20."
            ),
            Error::InvalidLightingCount => tr!(
                "The light settings of a layer must include all four lights."
            ),
            Error::InvalidDoublePressBehavior => tr!(
                "A double press cannot be held. Choose Tap once, Burst or Toggle hold."
            ),
            Error::ToggleOnRotation => tr!(
                "Knob turns cannot use Toggle hold. Choose Tap once or Burst."
            ),
            Error::InvalidLongPressTapCount => tr!(
                "A burst on long press must be 2 to 20 times."
            ),
            Error::UnsupportedGesture => tr!(
                "Knob turns cannot have a double press or long press."
            ),
            Error::InvalidName => tr!(
                "The keymap needs a name of at most 80 characters."
            ),
            Error::TooLarge => tr!(
                "The keymap is too large. It can be at most 32 KiB without spaces and line breaks, and the file at most 1 MiB."
            ),
            Error::InvalidApplication => tr!(
                "Choose a valid app."
            ),
            Error::InvalidStepCount => tr!(
                "A macro must have 1 to 32 steps."
            ),
            Error::InvalidDelay => tr!(
                "A wait in a macro must be 0.05 to 10 s."
            ),
            Error::InvalidLibraryName => tr!(
                "Every app and macro needs a name of at most 80 characters."
            ),
            Error::InvalidLibrarySlot => tr!(
                "You can have at most 16 macros and 16 apps, each numbered 0 to 15."
            ),
            Error::InvalidLibraryAction => tr!(
                "The list of apps and macros contains something that is neither."
            ),
            Error::DuplicateLibraryEntry => tr!(
                "Every app and macro needs its own valid ID and its own number."
            ),
            Error::MissingLibraryAction => tr!(
                "The app or macro used here no longer exists. Choose another one."
            ),
            Error::UnsupportedKeyEntry(kind, code) => tr!(
                "This key is not supported: type 0x{kind:02X}, code 0x{code:02X}."
            ),
            Error::TooManyKeyEntries => tr!(
                "An action can have at most 24 keys."
            ),
            Error::InvalidPointerDelta => tr!(
                "Pointer movement cannot be zero or more than 1000 px in any direction."
            ),
            Error::InvalidScrollDelta => tr!(
                "Scrolling cannot be zero or more than 10 notches in any direction."
            ),
            Error::NotQueueable => tr!(
                "This action cannot be used here."
            ),
            Error::InvalidHalo => tr!(
                "A halo needs its own ID, a name and 1 to 8 slots, each with a name. Slots cannot switch layers or use the library."
            ),
            Error::MissingHalo => tr!(
                "The halo used here does not exist."
            ),
            Error::Json(message) => tr!(
                "This is not a valid keymap file: {message}"
            ),
        };
        f.write_str(&text)
    }
}

impl std::error::Error for Error {}

impl From<serde_json::Error> for Error {
    fn from(e: serde_json::Error) -> Self {
        Error::Json(e.to_string())
    }
}
