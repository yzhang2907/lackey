//! In-app updates: state and pure logic, the background check loop, system notifications, download
//! and install, and the commands for the settings page.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use serde::Serialize;
use tauri::utils::config::BundleType;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_notification::NotificationExt;
use tauri_plugin_opener::OpenerExt;
use tauri_plugin_updater::UpdaterExt;

use crate::service::App;
use crate::text;

/// Whether this app may look for updates. Off, because Lackey has no releases and no update signing
/// key of its own yet: `plugins.updater.pubkey` in `tauri.conf.json` is still the key of HaloKey,
/// the project Lackey is based on. See `docs/04-releasing.md` for how to turn it on.
pub const UPDATES_ENABLED: bool = false;

/// Update state; serialized and passed straight to the front end (distinguished by the `state`
/// field).
#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum UpdateState {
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
pub enum UnsupportedReason {
    /// Updates are turned off for the whole app (`UPDATES_ENABLED`).
    Disabled,
    /// Running directly from source (not from an installer package).
    FromSource,
    /// Unsupported package type (AppImage, Rpm and so on).
    Bundle,
}

/// Wait after startup before the first check.
pub const FIRST_CHECK_DELAY: Duration = Duration::from_secs(30);
/// Interval between background checks.
pub const CHECK_INTERVAL: Duration = Duration::from_secs(6 * 60 * 60);
/// How long one check (fetching `latest.json`) may take. The plugin has no timeout by default, so a
/// stalled peer would keep the check holding `checking`, and no later manual or background check
/// could start. Used only for checks; downloads are not limited by it.
const CHECK_TIMEOUT: Duration = Duration::from_secs(30);

/// Event sent to the settings window on a state change; the payload is `UpdateState` as JSON.
const UPDATE_EVENT: &str = "lackey-update";

/// When the total download size is unknown, report progress every this many bytes.
const UNKNOWN_TOTAL_STEP: u64 = 256 * 1024;

/// Whether the current way of running supports updates; `None` means supported. `bundle_type()` is
/// always `App` on macOS, so also check that the executable is really inside an `.app`.
pub fn unsupported_reason(bundle: Option<BundleType>, exe: &Path) -> Option<UnsupportedReason> {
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
pub fn should_notify(available: &str, notified: Option<&str>) -> bool {
    notified != Some(available)
}

/// Whether to show a system notification: only for background checks. During a manual check the
/// user is looking at the result on the settings page, so the version is only recorded (see
/// `should_notify`), and later background checks do not notify about it either.
pub fn should_show_notification(manual: bool, available: &str, notified: Option<&str>) -> bool {
    !manual && should_notify(available, notified)
}

/// State after a failed check: a background check silently returns to `Idle`; only a manual check
/// reports the error.
pub fn after_check_error(manual: bool, message: String) -> UpdateState {
    if manual {
        UpdateState::Error { message }
    } else {
        UpdateState::Idle
    }
}

/// State after one failed check. A new version found earlier is kept (the tray item, install button
/// and pending all remain), for background and manual checks alike; everything else follows
/// `after_check_error`.
pub fn state_after_check_error(
    previous: &UpdateState,
    manual: bool,
    message: String,
) -> UpdateState {
    match previous {
        UpdateState::Available { .. } => previous.clone(),
        _ => after_check_error(manual, message),
    }
}

/// The decision when "Download and install" is clicked (see `Updates::begin_install`).
#[derive(Debug, PartialEq)]
enum InstallStart {
    /// Switched from `Available` to downloading; if the download or install fails, return to
    /// `Available` for this version.
    Started { version: String },
    /// Already downloading or installing (double click): do nothing this time, and it is not an
    /// error.
    AlreadyRunning,
    /// No update to install.
    NothingToInstall,
}

/// State after a failed download or install: back to the `Available` from when the new version was
/// found. pending was never taken, and the install button and tray item are still there, so
/// clicking again retries without a manual check first.
fn state_after_install_error(version: &str) -> UpdateState {
    UpdateState::Available {
        version: version.to_string(),
    }
}

/// Error text given to the settings page when a download or install fails (shown once, in the error
/// line only). If the user cancelled the system authorization, give a sentence in the UI language;
/// otherwise use the plugin's original error.
fn install_error_message(err: &tauri_plugin_updater::Error, lang: text::Lang) -> String {
    match err {
        tauri_plugin_updater::Error::AuthenticationFailed => text::install_cancelled(lang).into(),
        // The enum is non_exhaustive; everything else keeps its original text
        other => other.to_string(),
    }
}

/// Release notes page for this version. The version number comes from the remote latest.json and is
/// passed back through the front end, so only digits, letters, `.`, `-` and `+` are accepted (and
/// it must not contain `..`), to keep it from taking the browser to another path on GitHub; returns
/// `None` when invalid.
pub fn release_notes_url(version: &str) -> Option<String> {
    let ok = !version.is_empty()
        && !version.contains("..")
        && version
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '+'));
    ok.then(|| format!("https://github.com/yzhang2907/lackey/releases/tag/v{version}"))
}

/// State at startup: unsupported ways of running are always `Unsupported`; the rest start at
/// `Idle`.
fn initial_state(reason: Option<UnsupportedReason>) -> UpdateState {
    match reason {
        Some(reason) => UpdateState::Unsupported { reason },
        None => UpdateState::Idle,
    }
}

/// The version that can be installed; this alone decides whether the tray menu has an "Install
/// update" item.
fn available_version(state: &UpdateState) -> Option<&str> {
    match state {
        UpdateState::Available { version } => Some(version),
        _ => None,
    }
}

/// Rebuild the tray menu only when the installable version changes (entering or leaving
/// `Available`, or a different version), not for download progress.
fn tray_needs_refresh(old: &UpdateState, new: &UpdateState) -> bool {
    available_version(old) != available_version(new)
}

/// Downloading or installing.
fn install_running(state: &UpdateState) -> bool {
    matches!(
        state,
        UpdateState::Downloading { .. } | UpdateState::Installing
    )
}

/// Whether a check may start: no network access when unsupported; do not interrupt a check,
/// download or install in progress, so as not to overwrite its state.
fn can_check(state: &UpdateState) -> bool {
    !matches!(
        state,
        UpdateState::Unsupported { .. } | UpdateState::Checking
    ) && !install_running(state)
}

/// Download progress throttling: with a known total, report only when the integer percentage
/// changes; otherwise report every 256 KiB.
#[derive(Default)]
struct Progress {
    downloaded: u64,
    /// The mark at the last report (a percentage, or a count of 256 KiB blocks); the total does not
    /// change within one download, so the two kinds never mix.
    last_mark: Option<u64>,
}

impl Progress {
    /// Record a chunk of data; returns the new state when the UI needs refreshing.
    fn advance(&mut self, chunk: usize, total: Option<u64>) -> Option<UpdateState> {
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

/// Update state held by the app; `checking` is true while a check is running; `pending` is the
/// update that was found but not yet installed.
pub struct Updates {
    state: Mutex<UpdateState>,
    checking: AtomicBool,
    pending: tauri::async_runtime::Mutex<Option<tauri_plugin_updater::Update>>,
}

/// A check in progress; dropping it (check finished, failed or panicked) releases it so the next
/// check can start.
struct CheckRunning<'a>(&'a AtomicBool);

impl Drop for CheckRunning<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

impl Default for Updates {
    /// The initial state depends on how the app is run (package type and executable location).
    fn default() -> Self {
        let exe = tauri::utils::platform::current_exe().unwrap_or_else(|e| {
            eprintln!("[lackey] could not get the executable path, so path-based update support detection will not work: {e}");
            PathBuf::new()
        });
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

    fn current(&self) -> UpdateState {
        self.lock().clone()
    }

    /// The version that can currently be installed (used when rebuilding the tray menu).
    pub fn available_version(&self) -> Option<String> {
        available_version(&self.lock()).map(str::to_string)
    }

    /// Set the new state and return the old one.
    fn replace(&self, state: UpdateState) -> UpdateState {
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
    fn begin_check(&self, manual: bool) -> Result<(UpdateState, CheckRunning<'_>), UpdateState> {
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
    fn finish_check(&self, result: UpdateState) -> Result<UpdateState, UpdateState> {
        self.transition(|state| !install_running(state), result)
    }

    /// Start installing: only `Available` switches to downloading. The test and the replacement
    /// happen under the same lock, so double-clicking "Download and install" still downloads only
    /// once; the second click gets `AlreadyRunning`.
    fn begin_install(&self) -> InstallStart {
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

/// Set the new state and notify the settings window.
pub fn set_state(app: &AppHandle, state: UpdateState) {
    let old = app.state::<Updates>().replace(state.clone());
    publish(app, &old, &state);
}

/// The state has already been replaced: send the event, and rebuild the tray menu only if the
/// installable version changed.
fn publish(app: &AppHandle, old: &UpdateState, new: &UpdateState) {
    if let Err(e) = app.emit(UPDATE_EVENT, new) {
        eprintln!("[lackey] could not send the update state: {e}");
    }
    if tray_needs_refresh(old, new) {
        crate::tray::refresh_tray_menu(app, available_version(new));
    }
}

async fn find_update(
    app: &AppHandle,
) -> tauri_plugin_updater::Result<Option<tauri_plugin_updater::Update>> {
    app.updater_builder()
        .timeout(CHECK_TIMEOUT)
        .build()?
        .check()
        .await
}

/// Check for updates once and return the state afterwards. `manual` means the user clicked "Check
/// for updates": show "Checking" and report failures; a background check shows no progress and only
/// logs failures. A new version already found is not lost when a check fails (see
/// `state_after_check_error`). When unsupported, or while checking, downloading or installing, do
/// nothing and return the current state.
pub async fn check(app: &AppHandle, manual: bool) -> UpdateState {
    let updates = app.state::<Updates>();
    let (previous, _running) = match updates.begin_check(manual) {
        Ok(started) => started,
        Err(current) => return current,
    };
    if manual {
        publish(app, &previous, &UpdateState::Checking);
    }
    let (result, found) = match find_update(app).await {
        Ok(Some(update)) => (
            UpdateState::Available {
                version: update.version.clone(),
            },
            Some(update),
        ),
        Ok(None) => (UpdateState::UpToDate, None),
        Err(e) => {
            eprintln!("[lackey] update check failed: {e}");
            (
                state_after_check_error(&previous, manual, e.to_string()),
                None,
            )
        }
    };
    // Store the result while holding the pending lock: pending and the state stay consistent, and
    // an install must take this lock before it can take the update package
    let mut pending = updates.pending.lock().await;
    let old = match updates.finish_check(result.clone()) {
        Ok(old) => old,
        Err(current) => return current,
    };
    if let Some(update) = found {
        *pending = Some(update);
    }
    drop(pending);
    // Notify the settings page and rebuild the tray only if the state really changed; set the state
    // first (tray item, settings page hint), then send the notification
    if old != result {
        publish(app, &old, &result);
    }
    if let UpdateState::Available { version } = &result {
        notify_once(app, version, manual);
    }
    result
}

/// Handle each version only once: record its number in the settings file; one found by a background
/// check also shows a system notification (manual checks do not, see `should_show_notification`).
/// Sending fails when there is no notification service: only log it; the tray item and the settings
/// page hint are unaffected.
fn notify_once(app: &AppHandle, version: &str, manual: bool) {
    let config_path = &app.state::<App>().config_path;
    let settings = crate::settings::load_settings(config_path);
    let notified = settings.updates.notified_version.as_deref();
    if !should_notify(version, notified) {
        return;
    }
    let show = should_show_notification(manual, version, notified);
    let patch = serde_json::json!({ "updates": { "notifiedVersion": version } });
    if let Err(e) = crate::settings::patch_settings(config_path, &patch) {
        eprintln!("[lackey] could not record the notified version: {e}");
    }
    if show {
        let (title, body) = text::update_notification(text::resolve_lang(&settings.lang), version);
        if let Err(e) = app.notification().builder().title(title).body(body).show() {
            eprintln!("[lackey] could not send the system notification: {e}");
        }
    }
}

/// UI language from the settings (used to display error messages and the like).
fn ui_lang(app: &AppHandle) -> text::Lang {
    text::resolve_lang(&crate::settings::load_settings(&app.state::<App>().config_path).lang)
}

/// Download and install the currently available version. On success the app restarts (on Windows
/// the installer quits and restarts it) and this does not return. If a download or install is
/// already running, return `Ok` immediately without starting a second one. If the download or
/// install fails (including when the user cancels the authorization), the device service keeps
/// running, the state returns to `Available` (ready to retry), and the reason is passed to the
/// settings page as `Err`.
pub async fn install(app: &AppHandle) -> Result<(), String> {
    let updates = app.state::<Updates>();
    let version = match updates.begin_install() {
        InstallStart::Started { version } => version,
        InstallStart::AlreadyRunning => return Ok(()),
        InstallStart::NothingToInstall => {
            return Err(text::nothing_to_install(ui_lang(app)).to_string())
        }
    };
    // begin_install has already switched Available to downloading: notify the settings page and
    // remove the tray item
    publish(
        app,
        &UpdateState::Available {
            version: version.clone(),
        },
        &UpdateState::Downloading {
            downloaded: 0,
            total: None,
        },
    );
    // Clone rather than take: after a failed install the state returns to `Available`, and the
    // update package must still be there
    let pending = updates.pending.lock().await.clone();
    let Some(mut update) = pending else {
        // Cannot happen: pending is always stored before entering Available. Return to Idle and
        // fetch it again at the next check
        set_state(app, UpdateState::Idle);
        return Err(text::nothing_to_install(ui_lang(app)).to_string());
    };
    // The check timeout (CHECK_TIMEOUT) must not cut off the download: plugin 2.14 does not carry
    // it into `Update` anyway, but clear it explicitly here so that a different plugin version does
    // not turn into "large packages fail after 30 seconds".
    update.timeout = None;

    let mut progress = Progress::default();
    let downloaded = update
        .download(
            |chunk, total| {
                if let Some(state) = progress.advance(chunk, total) {
                    set_state(app, state);
                }
            },
            || {},
        )
        .await;
    let bytes = match downloaded {
        Ok(bytes) => bytes,
        Err(e) => {
            // The device service has not been stopped yet, so just return to the installable state
            // and report
            eprintln!("[lackey] could not download the update: {e}");
            set_state(app, state_after_install_error(&version));
            return Err(install_error_message(&e, ui_lang(app)));
        }
    };

    set_state(app, UpdateState::Installing);
    // Stop the device service first (same as the tray's "Quit": stop the heartbeat, hand control
    // back to the firmware), then install. Both steps block (waiting for the device thread to
    // finish and for system authorization), so run them on the blocking thread pool.
    let handle = app.clone();
    let installed = tauri::async_runtime::spawn_blocking(move || {
        crate::service::stop_service(&handle);
        update.install(bytes)
    })
    .await;
    let message = match installed {
        Ok(Ok(())) => app.restart(),
        Ok(Err(e)) => {
            eprintln!("[lackey] could not install the update: {e}");
            install_error_message(&e, ui_lang(app))
        }
        Err(e) => {
            eprintln!("[lackey] could not install the update: {e}");
            e.to_string()
        }
    };
    restore_service(app);
    set_state(app, state_after_install_error(&version));
    Err(message)
}

/// The install did not succeed: restart the device service from the current config, and the app
/// keeps running normally.
fn restore_service(app: &AppHandle) {
    let state = app.state::<App>();
    let mut service = state.service.lock().unwrap_or_else(PoisonError::into_inner);
    if service.is_none() {
        *service = Some(crate::service::spawn_service(app));
    }
}

/// Background checks: once 30 seconds after startup, then every 6 hours; each round re-reads "Check
/// for updates automatically" from the settings. The async runtime does not expose a timer, so
/// sleep in a separate thread and leave the check itself to Tauri's async runtime.
pub fn spawn_loop(app: AppHandle) {
    if !UPDATES_ENABLED {
        return;
    }
    let spawned = std::thread::Builder::new()
        .name("lackey-update".into())
        .spawn(move || {
            std::thread::sleep(FIRST_CHECK_DELAY);
            loop {
                let auto_check = crate::settings::load_settings(&app.state::<App>().config_path)
                    .updates
                    .auto_check;
                if auto_check {
                    tauri::async_runtime::block_on(check(&app, false));
                }
                std::thread::sleep(CHECK_INTERVAL);
            }
        });
    if let Err(e) = spawned {
        eprintln!("[lackey] could not start the background update check: {e}");
    }
}

/// Current update state; the settings page fetches it once when opened, then listens for the
/// `lackey-update` event.
#[tauri::command]
pub fn update_status(updates: State<'_, Updates>) -> UpdateState {
    updates.current()
}

/// Check for updates manually.
#[tauri::command]
pub async fn check_update(app: AppHandle) -> UpdateState {
    check(&app, true).await
}

/// Download and install the currently available version.
#[tauri::command]
pub async fn install_update(app: AppHandle) -> Result<(), String> {
    install(&app).await
}

/// Open this version's release notes in the system browser.
#[tauri::command]
pub fn open_release_notes(app: AppHandle, version: String) -> Result<(), String> {
    let url = release_notes_url(&version).ok_or_else(|| text::invalid_version(ui_lang(&app)))?;
    app.opener()
        .open_url(url, None::<&str>)
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;
    use tauri::utils::config::BundleType;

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
    fn install_errors_are_shown_as_text_and_cancel_reads_naturally() {
        // System authorization cancelled: give a sentence in the UI language instead of the
        // plugin's English error
        let cancelled = tauri_plugin_updater::Error::AuthenticationFailed;
        assert_eq!(
            install_error_message(&cancelled, text::Lang::En),
            "Authorization cancelled; you can try again later"
        );
        assert_eq!(
            install_error_message(&cancelled, text::Lang::Zh),
            "已取消授权，可以稍后再试"
        );
        // Everything else keeps the plugin's original text
        assert_eq!(
            install_error_message(
                &tauri_plugin_updater::Error::DebInstallFailed,
                text::Lang::Zh
            ),
            "Failed to install .deb package"
        );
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

    fn updates_in(state: UpdateState) -> Updates {
        Updates {
            state: Mutex::new(state),
            checking: AtomicBool::new(false),
            pending: Default::default(),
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
        assert_eq!(
            release_notes_url("0.2.0").as_deref(),
            Some("https://github.com/yzhang2907/lackey/releases/tag/v0.2.0")
        );
    }

    #[test]
    fn release_notes_url_rejects_versions_that_change_the_path() {
        // The version number comes from the remote latest.json and the front end, and must not be
        // able to take the browser to another path on GitHub
        assert_eq!(
            release_notes_url("1.2.3-rc.1+build.5").as_deref(),
            Some("https://github.com/yzhang2907/lackey/releases/tag/v1.2.3-rc.1+build.5")
        );
        for bad in [
            "",
            "0.2.0/../x",
            "0.2.0?x=1",
            "0.2.0#a",
            "../settings",
            "0.2 .0",
            "..",
        ] {
            assert_eq!(release_notes_url(bad), None, "{bad:?}");
        }
    }
}
