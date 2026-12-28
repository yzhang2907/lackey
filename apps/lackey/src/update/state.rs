//! The update states and the rules for moving between them, without any I/O.

use std::path::Path;

use serde::Serialize;
use tauri::utils::config::BundleType;

/// Update state; serialized and passed straight to the front end (distinguished by the `state`
/// field).
#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(tag = "state", rename_all = "camelCase")]
pub(crate) enum UpdateState {
    Unsupported { reason: UnsupportedReason },
    Idle,
    Checking,
    UpToDate,
    Available { version: String },
    Downloading { downloaded: u64, total: Option<u64> },
    Installing,
    Error { message: String },
}

/// Why in-app updates are unsupported.
#[derive(Serialize, Clone, Copy, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub(crate) enum UnsupportedReason {
    /// Updates are turned off for the whole app (`UPDATES_ENABLED`).
    Disabled,
    /// Running directly from source (not from an installer package).
    FromSource,
    /// Unsupported package type (AppImage, Rpm and so on).
    Bundle,
}

/// When the total download size is unknown, report progress every this many bytes.
const UNKNOWN_TOTAL_STEP: u64 = 256 * 1024;

/// Whether the current way of running supports updates; `None` means supported. `bundle_type()` is
/// always `App` on macOS, so also check that the executable is really inside an `.app`.
pub(super) fn unsupported_reason(
    bundle: Option<BundleType>,
    exe: &Path,
) -> Option<UnsupportedReason> {
    match bundle {
        Some(BundleType::Deb | BundleType::Msi | BundleType::Nsis) => None,
        Some(BundleType::App) => {
            let in_app = exe
                .to_string_lossy()
                .replace('\\', "/")
                .contains(".app/Contents/MacOS/");
            if in_app {
                None
            } else {
                Some(UnsupportedReason::FromSource)
            }
        }
        None => Some(UnsupportedReason::FromSource),
        Some(_) => Some(UnsupportedReason::Bundle),
    }
}

/// Notify only once per version: only a version not yet recorded needs handling (record it in the
/// settings file, and for a background check also show a notification).
pub(super) fn should_notify(available: &str, notified: Option<&str>) -> bool {
    notified != Some(available)
}

/// Whether to show a system notification: only for background checks. During a manual check the
/// user is looking at the result on the settings page, so the version is only recorded (see
/// `should_notify`), and later background checks do not notify about it either.
pub(super) fn should_show_notification(
    manual: bool,
    available: &str,
    notified: Option<&str>,
) -> bool {
    !manual && should_notify(available, notified)
}

/// State after a failed check: a background check silently returns to `Idle`; only a manual check
/// reports the error.
pub(super) fn after_check_error(manual: bool, message: String) -> UpdateState {
    if manual {
        UpdateState::Error { message }
    } else {
        UpdateState::Idle
    }
}

/// State after one failed check. A new version found earlier is kept (the tray item, install button
/// and pending all remain), for background and manual checks alike; everything else follows
/// `after_check_error`.
pub(super) fn state_after_check_error(
    previous: &UpdateState,
    manual: bool,
    message: String,
) -> UpdateState {
    match previous {
        UpdateState::Available { .. } => previous.clone(),
        _ => after_check_error(manual, message),
    }
}

/// State after a failed download or install: back to the `Available` from when the new version was
/// found. pending was never taken, and the install button and tray item are still there, so
/// clicking again retries without a manual check first.
pub(super) fn state_after_install_error(version: &str) -> UpdateState {
    UpdateState::Available {
        version: version.to_string(),
    }
}

/// State at startup: unsupported ways of running are always `Unsupported`; the rest start at
/// `Idle`.
pub(super) fn initial_state(reason: Option<UnsupportedReason>) -> UpdateState {
    match reason {
        Some(reason) => UpdateState::Unsupported { reason },
        None => UpdateState::Idle,
    }
}

/// The version that can be installed; this alone decides whether the tray menu has an "Install
/// update" item.
pub(super) fn available_version(state: &UpdateState) -> Option<&str> {
    match state {
        UpdateState::Available { version } => Some(version),
        _ => None,
    }
}

/// Rebuild the tray menu only when the installable version changes (entering or leaving
/// `Available`, or a different version), not for download progress.
pub(super) fn tray_needs_refresh(old: &UpdateState, new: &UpdateState) -> bool {
    available_version(old) != available_version(new)
}

/// Downloading or installing.
pub(super) fn install_running(state: &UpdateState) -> bool {
    matches!(
        state,
        UpdateState::Downloading { .. } | UpdateState::Installing
    )
}

/// Whether a check may start: no network access when unsupported; do not interrupt a check,
/// download or install in progress, so as not to overwrite its state.
pub(super) fn can_check(state: &UpdateState) -> bool {
    !matches!(
        state,
        UpdateState::Unsupported { .. } | UpdateState::Checking
    ) && !install_running(state)
}

/// Download progress throttling: with a known total, report only when the integer percentage
/// changes; otherwise report every 256 KiB.
#[derive(Default)]
pub(super) struct Progress {
    downloaded: u64,
    /// The mark at the last report (a percentage, or a count of 256 KiB blocks); the total does not
    /// change within one download, so the two kinds never mix.
    last_mark: Option<u64>,
}

impl Progress {
    /// Record a chunk of data; returns the new state when the UI needs refreshing.
    pub(super) fn advance(&mut self, chunk: usize, total: Option<u64>) -> Option<UpdateState> {
        // Treat a 0 from the server as unknown, to avoid dividing by zero and showing x / 0 in the
        // UI
        let total = total.filter(|&t| t > 0);
        self.downloaded = self
            .downloaded
            .saturating_add(u64::try_from(chunk).unwrap_or(u64::MAX));
        let mark = match total {
            Some(total) => self.downloaded.min(total).saturating_mul(100) / total,
            None => self.downloaded / UNKNOWN_TOTAL_STEP,
        };
        if self.last_mark == Some(mark) {
            return None;
        }
        self.last_mark = Some(mark);
        Some(UpdateState::Downloading {
            downloaded: self.downloaded,
            total,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_installed_packages_check_for_updates() {
        let plain = Path::new("/home/u/lackey/target/release/lackey-app");
        let app = Path::new("/Applications/lackey.app/Contents/MacOS/lackey-app");
        assert_eq!(unsupported_reason(Some(BundleType::Deb), plain), None);
        assert_eq!(unsupported_reason(Some(BundleType::Nsis), plain), None);
        assert_eq!(unsupported_reason(Some(BundleType::Msi), plain), None);
        assert_eq!(
            unsupported_reason(None, plain),
            Some(UnsupportedReason::FromSource)
        );
        assert_eq!(
            unsupported_reason(Some(BundleType::AppImage), plain),
            Some(UnsupportedReason::Bundle)
        );
        assert_eq!(
            unsupported_reason(Some(BundleType::Rpm), plain),
            Some(UnsupportedReason::Bundle)
        );
        // bundle_type() is always App on macOS: check whether the path is inside an .app
        assert_eq!(unsupported_reason(Some(BundleType::App), app), None);
        assert_eq!(
            unsupported_reason(Some(BundleType::App), plain),
            Some(UnsupportedReason::FromSource)
        );
    }

    #[test]
    fn each_version_is_notified_once() {
        assert!(should_notify("0.2.0", None));
        assert!(should_notify("0.2.0", Some("0.1.1")));
        assert!(!should_notify("0.2.0", Some("0.2.0")));
    }

    #[test]
    fn only_background_checks_show_a_notification() {
        // A background check finds a version not notified about yet: show a notification
        assert!(should_show_notification(false, "0.2.0", None));
        assert!(should_show_notification(false, "0.2.0", Some("0.1.1")));
        // Manual check: the user is on the settings page, so no notification, but the version is
        // still recorded (should_notify is true)
        assert!(!should_show_notification(true, "0.2.0", None));
        assert!(should_notify("0.2.0", None));
        // Once recorded, background checks do not notify about this version either
        assert!(!should_show_notification(false, "0.2.0", Some("0.2.0")));
    }

    #[test]
    fn background_check_failures_stay_quiet() {
        assert_eq!(
            after_check_error(false, "offline".into()),
            UpdateState::Idle
        );
        assert_eq!(
            after_check_error(true, "offline".into()),
            UpdateState::Error {
                message: "offline".into()
            }
        );
    }

    #[test]
    fn unsupported_builds_start_unsupported_others_idle() {
        assert_eq!(initial_state(None), UpdateState::Idle);
        assert_eq!(
            initial_state(Some(UnsupportedReason::Bundle)),
            UpdateState::Unsupported {
                reason: UnsupportedReason::Bundle
            }
        );
    }

    #[test]
    fn tray_menu_is_rebuilt_only_when_the_available_version_changes() {
        let available = |v: &str| UpdateState::Available { version: v.into() };
        let downloading = |n| UpdateState::Downloading {
            downloaded: n,
            total: Some(100),
        };
        assert_eq!(available_version(&available("0.2.0")), Some("0.2.0"));
        assert_eq!(available_version(&UpdateState::Checking), None);
        // Entering or leaving Available, or a different version: rebuild
        assert!(tray_needs_refresh(
            &UpdateState::Checking,
            &available("0.2.0")
        ));
        assert!(tray_needs_refresh(&available("0.2.0"), &downloading(0)));
        assert!(tray_needs_refresh(&available("0.2.0"), &available("0.2.1")));
        // Download progress, or switching between ordinary states: do not rebuild
        assert!(!tray_needs_refresh(&downloading(1), &downloading(2)));
        assert!(!tray_needs_refresh(
            &UpdateState::Idle,
            &UpdateState::Checking
        ));
        assert!(!tray_needs_refresh(
            &available("0.2.0"),
            &available("0.2.0")
        ));
    }

    #[test]
    fn checks_never_run_unsupported_or_over_a_running_check_or_install() {
        for s in [
            UpdateState::Unsupported {
                reason: UnsupportedReason::FromSource,
            },
            UpdateState::Downloading {
                downloaded: 0,
                total: None,
            },
            UpdateState::Installing,
            UpdateState::Checking,
        ] {
            assert!(!can_check(&s), "{s:?}");
        }
        for s in [
            UpdateState::Idle,
            UpdateState::UpToDate,
            UpdateState::Available {
                version: "0.2.0".into(),
            },
            UpdateState::Error {
                message: "offline".into(),
            },
        ] {
            assert!(can_check(&s), "{s:?}");
        }
    }

    #[test]
    fn a_failed_check_keeps_a_known_update() {
        let available = UpdateState::Available {
            version: "0.2.0".into(),
        };
        // A new version already found is kept when a background or manual check fails (the tray
        // item and install button do not disappear)
        assert_eq!(
            state_after_check_error(&available, false, "offline".into()),
            available
        );
        assert_eq!(
            state_after_check_error(&available, true, "offline".into()),
            available
        );
        // Everything else as before: background checks silently return to Idle, manual ones report
        // the error
        assert_eq!(
            state_after_check_error(&UpdateState::Idle, false, "offline".into()),
            UpdateState::Idle
        );
        for previous in [UpdateState::Idle, UpdateState::UpToDate] {
            assert_eq!(
                state_after_check_error(&previous, true, "offline".into()),
                UpdateState::Error {
                    message: "offline".into()
                }
            );
        }
    }

    #[test]
    fn progress_with_known_total_is_reported_once_per_percent() {
        let mut progress = Progress::default();
        let reports: Vec<UpdateState> = (0..1000)
            .filter_map(|_| progress.advance(10, Some(10_000)))
            .collect();
        // One report for the first chunk (0%), then one each for 1%..100%
        assert_eq!(reports.len(), 101);
        assert_eq!(
            reports[0],
            UpdateState::Downloading {
                downloaded: 10,
                total: Some(10_000)
            }
        );
        assert_eq!(
            reports[1],
            UpdateState::Downloading {
                downloaded: 100,
                total: Some(10_000)
            }
        );
        assert_eq!(
            reports.last(),
            Some(&UpdateState::Downloading {
                downloaded: 10_000,
                total: Some(10_000)
            })
        );
    }

    #[test]
    fn progress_with_unknown_total_is_reported_every_256_kib() {
        let mut progress = Progress::default();
        let reports: Vec<UpdateState> = (0..16)
            .filter_map(|_| progress.advance(64 * 1024, None))
            .collect();
        // One report for the first chunk, then one per full 256 KiB (1 MiB in total)
        let downloaded: Vec<u64> = reports
            .iter()
            .map(|s| match s {
                UpdateState::Downloading {
                    downloaded,
                    total: None,
                } => *downloaded,
                other => panic!("{other:?}"),
            })
            .collect();
        assert_eq!(
            downloaded,
            [64 * 1024, 256 * 1024, 512 * 1024, 768 * 1024, 1024 * 1024]
        );
        // A total size of 0 (an odd value from the server) is treated as unknown, with no division
        // by zero
        let mut zero = Progress::default();
        assert_eq!(
            zero.advance(1, Some(0)),
            Some(UpdateState::Downloading {
                downloaded: 1,
                total: None
            })
        );
        assert_eq!(zero.advance(1, Some(0)), None);
    }

    #[test]
    fn state_json_matches_the_frontend_contract() {
        assert_eq!(
            serde_json::to_value(UpdateState::Downloading {
                downloaded: 5,
                total: Some(9)
            })
            .unwrap(),
            serde_json::json!({ "state": "downloading", "downloaded": 5, "total": 9 })
        );
        assert_eq!(
            serde_json::to_value(UpdateState::Unsupported {
                reason: UnsupportedReason::FromSource
            })
            .unwrap(),
            serde_json::json!({ "state": "unsupported", "reason": "fromSource" })
        );
    }
}
