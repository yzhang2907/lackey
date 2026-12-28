//! The update state held by the app, and the locked transitions on it.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

use super::UPDATES_ENABLED;
use super::state::{
    UnsupportedReason, UpdateState, available_version, can_check, initial_state, install_running,
    unsupported_reason,
};

/// The decision when "Download and install" is clicked (see `Updates::begin_install`).
#[derive(Debug, PartialEq)]
pub(super) enum InstallStart {
    /// Switched from `Available` to downloading; if the download or install fails, return to
    /// `Available` for this version.
    Started { version: String },
    /// Already downloading or installing (double click): do nothing this time, and it is not an
    /// error.
    AlreadyRunning,
    /// No update to install.
    NothingToInstall,
}

/// Update state held by the app; `checking` is true while a check is running; `pending` is the
/// update that was found but not yet installed.
pub(crate) struct Updates {
    state: Mutex<UpdateState>,
    checking: AtomicBool,
    pub(super) pending: tauri::async_runtime::Mutex<Option<tauri_plugin_updater::Update>>,
}

/// A check in progress; dropping it (check finished, failed or panicked) releases it so the next
/// check can start.
pub(super) struct CheckRunning<'a>(&'a AtomicBool);

impl Drop for CheckRunning<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

impl Default for Updates {
    /// The initial state depends on how the app is run (package type and executable location).
    fn default() -> Self {
        // The logger does not exist yet when this runs; `spawn_loop` reports a missing path.
        let exe = tauri::utils::platform::current_exe().unwrap_or_default();
        let reason = if UPDATES_ENABLED {
            unsupported_reason(tauri::utils::platform::bundle_type(), &exe)
        } else {
            Some(UnsupportedReason::Disabled)
        };
        Updates {
            state: Mutex::new(initial_state(reason)),
            checking: AtomicBool::new(false),
            pending: Default::default(),
        }
    }
}

impl Updates {
    fn lock(&self) -> MutexGuard<'_, UpdateState> {
        // The state is always one complete value, so keep using it even when the lock is poisoned
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn current(&self) -> UpdateState {
        self.lock().clone()
    }

    /// The version that can currently be installed (used when rebuilding the tray menu).
    pub(crate) fn available_version(&self) -> Option<String> {
        available_version(&self.lock()).map(str::to_string)
    }

    /// Set the new state and return the old one.
    pub(super) fn replace(&self, state: UpdateState) -> UpdateState {
        std::mem::replace(&mut *self.lock(), state)
    }

    /// If `allowed(current state)` is true, switch to `next` and return `Ok(old state)`; otherwise
    /// change nothing and return `Err(current state)`. The test and the replacement happen under
    /// the same lock, so no other thread can get in between.
    fn transition(
        &self,
        allowed: fn(&UpdateState) -> bool,
        next: UpdateState,
    ) -> Result<UpdateState, UpdateState> {
        let mut state = self.lock();
        if allowed(&state) {
            Ok(std::mem::replace(&mut *state, next))
        } else {
            Err(state.clone())
        }
    }

    /// Start a check and return the state before it; if updates are unsupported, a download or
    /// install is in progress, or a check is already running, do not start and return `Err(current
    /// state)`. A manual check switches the state to `Checking`; a background check leaves the
    /// state alone, so the tray item and install button stay as they are.
    pub(super) fn begin_check(
        &self,
        manual: bool,
    ) -> Result<(UpdateState, CheckRunning<'_>), UpdateState> {
        let mut state = self.lock();
        if !can_check(&state) || self.checking.swap(true, Ordering::AcqRel) {
            return Err(state.clone());
        }
        let running = CheckRunning(&self.checking);
        let previous = if manual {
            std::mem::replace(&mut *state, UpdateState::Checking)
        } else {
            state.clone()
        };
        Ok((previous, running))
    }

    /// Store the check result and return the old state. A background check does not occupy the
    /// state, so the user may have started an install meanwhile: in that case do not overwrite it,
    /// and return `Err(current state)`.
    pub(super) fn finish_check(&self, result: UpdateState) -> Result<UpdateState, UpdateState> {
        self.transition(|state| !install_running(state), result)
    }

    /// Start installing: only `Available` switches to downloading. The test and the replacement
    /// happen under the same lock, so double-clicking "Download and install" still downloads only
    /// once; the second click gets `AlreadyRunning`.
    pub(super) fn begin_install(&self) -> InstallStart {
        let mut state = self.lock();
        match &*state {
            UpdateState::Available { version } => {
                let version = version.clone();
                *state = UpdateState::Downloading {
                    downloaded: 0,
                    total: None,
                };
                InstallStart::Started { version }
            }
            running if install_running(running) => InstallStart::AlreadyRunning,
            _ => InstallStart::NothingToInstall,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::state::{state_after_install_error, tray_needs_refresh};
    use super::*;

    #[test]
    fn updates_are_off_and_no_check_can_start() {
        let updates = Updates::default();
        let off = UpdateState::Unsupported {
            reason: UnsupportedReason::Disabled,
        };
        assert_eq!(updates.current(), off);
        for manual in [true, false] {
            assert_eq!(updates.begin_check(manual).err(), Some(off.clone()));
        }
        assert_eq!(updates.begin_install(), InstallStart::NothingToInstall);
        assert_eq!(
            serde_json::to_value(&off).unwrap(),
            serde_json::json!({ "state": "unsupported", "reason": "disabled" })
        );
    }

    #[test]
    fn install_only_starts_from_available() {
        let updates = updates_in(UpdateState::Available {
            version: "0.2.0".into(),
        });
        assert_eq!(
            updates.begin_install(),
            InstallStart::Started {
                version: "0.2.0".into()
            }
        );
        for s in [
            UpdateState::Idle,
            UpdateState::Checking,
            UpdateState::UpToDate,
            UpdateState::Error {
                message: "offline".into(),
            },
        ] {
            let updates = updates_in(s.clone());
            assert_eq!(updates.begin_install(), InstallStart::NothingToInstall);
            assert_eq!(
                updates.current(),
                s,
                "the state does not change unless a check starts"
            );
        }
    }

    #[test]
    fn a_failed_install_goes_back_to_available_and_can_be_retried() {
        let available = UpdateState::Available {
            version: "0.2.0".into(),
        };
        let updates = updates_in(available.clone());
        let InstallStart::Started { version } = updates.begin_install() else {
            panic!("the install should have started");
        };
        // Failed download or install (including cancelled authorization): back to Available for the
        // same version, and the tray item and install button return
        let old = updates.replace(state_after_install_error(&version));
        assert!(install_running(&old));
        assert_eq!(updates.current(), available);
        assert_eq!(updates.available_version().as_deref(), Some("0.2.0"));
        assert!(tray_needs_refresh(&old, &available));
        // No manual check needed first: clicking again starts over
        assert_eq!(
            updates.begin_install(),
            InstallStart::Started {
                version: "0.2.0".into()
            }
        );
    }

    fn updates_in(state: UpdateState) -> Updates {
        Updates {
            state: Mutex::new(state),
            checking: AtomicBool::new(false),
            pending: Default::default(),
        }
    }

    #[test]
    fn background_checks_keep_the_state_and_only_one_check_runs_at_a_time() {
        let available = UpdateState::Available {
            version: "0.2.0".into(),
        };
        let updates = updates_in(available.clone());
        let (previous, running) = updates.begin_check(false).unwrap();
        assert_eq!(previous, available);
        assert_eq!(
            updates.current(),
            available,
            "a background check does not show Checking"
        );
        // A check is still running: another one (manual or background) does not start, and the
        // state is unchanged
        assert_eq!(updates.begin_check(true).err(), Some(available.clone()));
        assert_eq!(updates.begin_check(false).err(), Some(available.clone()));
        assert_eq!(updates.current(), available);
        drop(running);
        // After the previous one has finished, a manual check shows Checking
        let (previous, _running) = updates.begin_check(true).unwrap();
        assert_eq!(previous, available);
        assert_eq!(updates.current(), UpdateState::Checking);
        // No check when unsupported or while downloading
        let downloading = UpdateState::Downloading {
            downloaded: 1,
            total: None,
        };
        assert_eq!(
            updates_in(downloading.clone()).begin_check(false).err(),
            Some(downloading)
        );
    }

    #[test]
    fn a_check_result_never_overwrites_a_running_install() {
        // The user clicked install during a background check: discard the result and leave the
        // download state alone
        let downloading = UpdateState::Downloading {
            downloaded: 5,
            total: Some(9),
        };
        let updates = updates_in(downloading.clone());
        assert_eq!(
            updates.finish_check(UpdateState::UpToDate),
            Err(downloading.clone())
        );
        assert_eq!(updates.current(), downloading);
        let updates = updates_in(UpdateState::Installing);
        assert_eq!(
            updates.finish_check(UpdateState::UpToDate),
            Err(UpdateState::Installing)
        );
        let updates = updates_in(UpdateState::Checking);
        assert_eq!(
            updates.finish_check(UpdateState::UpToDate),
            Ok(UpdateState::Checking)
        );
        assert_eq!(updates.current(), UpdateState::UpToDate);
    }

    #[test]
    fn a_second_install_while_one_is_running_does_nothing() {
        let updates = updates_in(UpdateState::Available {
            version: "0.2.0".into(),
        });
        let starting = UpdateState::Downloading {
            downloaded: 0,
            total: None,
        };
        assert_eq!(
            updates.begin_install(),
            InstallStart::Started {
                version: "0.2.0".into()
            }
        );
        assert_eq!(updates.current(), starting);
        assert_eq!(updates.available_version(), None);
        // Second click of a double click: already downloading, so do not start again (install
        // returns Ok, with no error and no second download), and the state is unchanged
        assert_eq!(updates.begin_install(), InstallStart::AlreadyRunning);
        assert_eq!(updates.current(), starting);
        // The same during the install phase
        let updates = updates_in(UpdateState::Installing);
        assert_eq!(updates.begin_install(), InstallStart::AlreadyRunning);
        assert_eq!(updates.current(), UpdateState::Installing);
    }
}
