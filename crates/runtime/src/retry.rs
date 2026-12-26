//! Retry timing for opening the injector and for the late read of the device keymap.

use std::time::{Duration, Instant};

use lackey_input::Injector;

use crate::InjectorFactory;

/// Retry after the injector failed to open: only tried when there are key events, with at least
/// [`InjectorRetry::INTERVAL`] between attempts.
pub(crate) struct InjectorRetry {
    pub(crate) factory: InjectorFactory,
    pub(crate) last_attempt: Instant,
    /// The text written to `last_error` when opening failed; after recovery only this one is
    /// cleared, without overwriting other errors that came later.
    pub(crate) error: String,
}

impl InjectorRetry {
    pub(crate) const INTERVAL: Duration = Duration::from_secs(2);

    /// Returns `None` if the interval since the last attempt has not passed; otherwise calls the
    /// factory again.
    pub(crate) fn attempt(
        &mut self,
        now: Instant,
    ) -> Option<Result<Box<dyn Injector>, lackey_input::Error>> {
        if now.duration_since(self.last_attempt) < Self::INTERVAL {
            return None;
        }
        self.last_attempt = now;
        Some((self.factory)())
    }
}

/// The device keymap could not be read at startup and the factory mapping is used for now: read it
/// once the key unit is online, backing off on failure.
pub(crate) struct PendingKeymap {
    pub(crate) next_attempt: Instant,
    backoff: Duration,
    /// The error reported most recently; the same error is not reported again, and it is cleared by
    /// this text once the read succeeds or the user changes the keymap.
    pub(crate) error: String,
}

impl PendingKeymap {
    const MIN_BACKOFF: Duration = Duration::from_secs(2);
    pub(crate) const MAX_BACKOFF: Duration = Duration::from_secs(30);

    pub(crate) fn new(error: String, now: Instant) -> PendingKeymap {
        PendingKeymap {
            next_attempt: now,
            backoff: Self::MIN_BACKOFF,
            error,
        }
    }

    /// Reconnected: may read again right away.
    pub(crate) fn reset(&mut self, now: Instant) {
        self.next_attempt = now;
        self.backoff = Self::MIN_BACKOFF;
    }

    /// Still could not read it: schedule the next attempt; returns whether to report this error
    /// (only when it differs from the last one).
    pub(crate) fn failed(&mut self, error: &str, now: Instant) -> bool {
        self.next_attempt = now + self.backoff;
        self.backoff = (self.backoff * 2).min(Self::MAX_BACKOFF);
        let new = self.error != error;
        self.error = error.to_string();
        new
    }
}
