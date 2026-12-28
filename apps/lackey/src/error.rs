//! Error of the Tauri commands.

use std::sync::PoisonError;

use lackey_i18n::tr;
use serde::{Serialize, Serializer};

type Source = Box<dyn std::error::Error + Send + Sync>;

/// Why a command failed. The front end shows the text as it is, so an error serializes as its text,
/// in the current language.
#[derive(Debug)]
pub(crate) enum Error {
    /// The device service is not up (or is restarting).
    ServiceNotRunning,
    /// The device thread has exited, so commands cannot be sent.
    DeviceThreadStopped,
    /// The device thread did not answer a command in time.
    NoReply,
    /// A thread panicked while it held the app state.
    StatePoisoned,
    /// The request cannot be carried out; the text says why and what to do.
    Rejected(String),
    /// The device refused or failed a command.
    Device(lackey_runtime::Error),
    /// The keymap is not valid.
    Keymap(lackey_host::Error),
    /// JSON could not be read or written.
    Json(serde_json::Error),
    /// A failure with a text of its own, which already includes the text of the cause.
    Failed { text: String, source: Source },
}

impl Error {
    /// `text` already includes the text of `source`.
    pub(crate) fn failed(text: String, source: impl Into<Source>) -> Error {
        Error::Failed {
            text,
            source: source.into(),
        }
    }

    /// A failure whose own text is all there is to say.
    pub(crate) fn other(source: impl Into<Source>) -> Error {
        let source = source.into();
        Error::Failed {
            text: source.to_string(),
            source,
        }
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::ServiceNotRunning => {
                f.write_str(&tr!("Lackey is not talking to the device. Restart Lackey."))
            }
            Error::DeviceThreadStopped => f.write_str(&tr!(
                "Lackey stopped talking to the device. Restart Lackey."
            )),
            Error::NoReply => f.write_str(&tr!("The device did not reply in time")),
            Error::StatePoisoned => f.write_str("poisoned lock: another task failed inside"),
            Error::Rejected(text) | Error::Failed { text, .. } => f.write_str(text),
            Error::Device(e) => e.fmt(f),
            Error::Keymap(e) => e.fmt(f),
            Error::Json(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for Error {
    /// `Device`, `Keymap` and `Json` show the wrapped error as it is, so they pass on its cause
    /// rather than repeating its text in the chain.
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Error::Device(e) => e.source(),
            Error::Keymap(e) => e.source(),
            Error::Json(e) => e.source(),
            Error::Failed { source, .. } => Some(source.as_ref()),
            Error::ServiceNotRunning
            | Error::DeviceThreadStopped
            | Error::NoReply
            | Error::StatePoisoned
            | Error::Rejected(_) => None,
        }
    }
}

impl Serialize for Error {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<T> From<PoisonError<T>> for Error {
    fn from(_: PoisonError<T>) -> Self {
        Error::StatePoisoned
    }
}

impl From<lackey_runtime::Error> for Error {
    fn from(e: lackey_runtime::Error) -> Self {
        Error::Device(e)
    }
}

impl From<lackey_host::Error> for Error {
    fn from(e: lackey_host::Error) -> Self {
        Error::Keymap(e)
    }
}

impl From<serde_json::Error> for Error {
    fn from(e: serde_json::Error) -> Self {
        Error::Json(e)
    }
}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Error::other(e)
    }
}

#[cfg(test)]
mod tests {
    use std::error::Error as _;

    use super::*;

    #[test]
    fn errors_reach_the_front_end_as_plain_text() {
        // No language is set in tests, so the texts are in the default English
        assert_eq!(
            serde_json::to_value(Error::from(lackey_runtime::Error::NotConnected)).unwrap(),
            serde_json::json!("Receiver not connected")
        );
        assert_eq!(
            serde_json::to_value(Error::Rejected("no".into())).unwrap(),
            serde_json::json!("no")
        );
    }

    #[test]
    fn a_failure_keeps_its_cause() {
        let cause = std::io::Error::from(std::io::ErrorKind::PermissionDenied);
        let error = Error::failed(format!("Could not write x: {cause}"), cause);
        assert!(error.to_string().starts_with("Could not write x: "));
        let source = error.source().unwrap();
        let io: &std::io::Error = source.downcast_ref().unwrap();
        assert_eq!(io.kind(), std::io::ErrorKind::PermissionDenied);
    }
}
