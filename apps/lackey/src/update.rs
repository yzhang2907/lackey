//! In-app updates: the background check loop, system notifications, download and install, and the
//! commands for the settings page.

mod holder;
mod state;

use std::sync::PoisonError;
use std::time::Duration;

use lackey_i18n::tr;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_notification::NotificationExt;
use tauri_plugin_opener::OpenerExt;
use tauri_plugin_updater::UpdaterExt;

use crate::error::Error;
use crate::service::App;

use holder::InstallStart;
pub(crate) use holder::Updates;
use state::{
    Progress, UpdateState, available_version, should_notify, should_show_notification,
    state_after_check_error, state_after_install_error, tray_needs_refresh,
};

/// Whether this app may look for updates. Off, because Lackey has no releases and no update signing
/// key of its own yet: `plugins.updater.pubkey` in `tauri.conf.json` is still the key of HaloKey,
/// the project Lackey is based on. See `docs/04-releasing.md` for how to turn it on.
pub(crate) const UPDATES_ENABLED: bool = false;

/// Wait after startup before the first check.
const FIRST_CHECK_DELAY: Duration = Duration::from_secs(30);
/// Interval between background checks.
const CHECK_INTERVAL: Duration = Duration::from_secs(6 * 60 * 60);
/// How long one check (fetching `latest.json`) may take. The plugin has no timeout by default, so a
/// stalled peer would keep the check holding `checking`, and no later manual or background check
/// could start. Used only for checks; downloads are not limited by it.
const CHECK_TIMEOUT: Duration = Duration::from_secs(30);

/// Event sent to the settings window on a state change; the payload is `UpdateState` as JSON.
const UPDATE_EVENT: &str = "lackey-update";

/// Error text given to the settings page when a download or install fails (shown once, in the error
/// line only). If the user cancelled the system authorization, give a sentence in the UI language;
/// otherwise use the plugin's original error.
fn install_error_message(err: &tauri_plugin_updater::Error) -> String {
    match err {
        tauri_plugin_updater::Error::AuthenticationFailed => {
            tr!("Authorization cancelled; you can try again later")
        }
        // The enum is non_exhaustive; everything else keeps its original text
        other => other.to_string(),
    }
}

/// Release notes page for this version. The version number comes from the remote latest.json and is
/// passed back through the front end, so only digits, letters, `.`, `-` and `+` are accepted (and
/// it must not contain `..`), to keep it from taking the browser to another path on GitHub; returns
/// `None` when invalid.
fn release_notes_url(version: &str) -> Option<String> {
    let ok = !version.is_empty()
        && !version.contains("..")
        && version
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '+'));
    ok.then(|| format!("https://github.com/yzhang2907/lackey/releases/tag/v{version}"))
}

/// Set the new state and notify the settings window.
fn set_state(app: &AppHandle, state: UpdateState) {
    let old = app.state::<Updates>().replace(state.clone());
    publish(app, &old, &state);
}

/// The state has already been replaced: send the event, and rebuild the tray menu only if the
/// installable version changed.
fn publish(app: &AppHandle, old: &UpdateState, new: &UpdateState) {
    if let Err(e) = app.emit(UPDATE_EVENT, new) {
        log::warn!("could not send the update state: {e}");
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
async fn check(app: &AppHandle, manual: bool) -> UpdateState {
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
            log::warn!("update check failed: {e}");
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
        log::warn!("could not record the notified version: {e}");
    }
    if show {
        let title = tr!("Lackey v{version} is available");
        let body = tr!("Open Settings to install it.");
        if let Err(e) = app.notification().builder().title(title).body(body).show() {
            log::warn!("could not send the system notification: {e}");
        }
    }
}

/// Download and install the currently available version. On success the app restarts (on Windows
/// the installer quits and restarts it) and this does not return. If a download or install is
/// already running, return `Ok` immediately without starting a second one. If the download or
/// install fails (including when the user cancels the authorization), the device service keeps
/// running, the state returns to `Available` (ready to retry), and the reason is passed to the
/// settings page as `Err`.
async fn install(app: &AppHandle) -> Result<(), Error> {
    let updates = app.state::<Updates>();
    let version = match updates.begin_install() {
        InstallStart::Started { version } => version,
        InstallStart::AlreadyRunning => return Ok(()),
        InstallStart::NothingToInstall => return Err(Error::Rejected(tr!("No update to install"))),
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
        return Err(Error::Rejected(tr!("No update to install")));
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
            log::warn!("could not download the update: {e}");
            set_state(app, state_after_install_error(&version));
            return Err(Error::failed(install_error_message(&e), e));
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
    let error = match installed {
        Ok(Ok(())) => app.restart(),
        Ok(Err(e)) => {
            log::warn!("could not install the update: {e}");
            Error::failed(install_error_message(&e), e)
        }
        Err(e) => {
            log::warn!("could not install the update: {e}");
            Error::other(e)
        }
    };
    restore_service(app);
    set_state(app, state_after_install_error(&version));
    Err(error)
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
pub(crate) fn spawn_loop(app: AppHandle) {
    if !UPDATES_ENABLED {
        return;
    }
    if let Err(e) = tauri::utils::platform::current_exe() {
        log::warn!(
            "could not get the executable path, so path-based update support detection will not work: {e}"
        );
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
        log::warn!("could not start the background update check: {e}");
    }
}

/// Current update state; the settings page fetches it once when opened, then listens for the
/// `lackey-update` event.
#[tauri::command]
pub(crate) fn update_status(updates: State<'_, Updates>) -> UpdateState {
    updates.current()
}

/// Check for updates manually.
#[tauri::command]
pub(crate) async fn check_update(app: AppHandle) -> UpdateState {
    check(&app, true).await
}

/// Download and install the currently available version.
#[tauri::command]
pub(crate) async fn install_update(app: AppHandle) -> Result<(), Error> {
    install(&app).await
}

/// Open this version's release notes in the system browser.
#[tauri::command]
pub(crate) fn open_release_notes(app: AppHandle, version: String) -> Result<(), Error> {
    let url = release_notes_url(&version)
        .ok_or_else(|| Error::Rejected(tr!("Invalid version number")))?;
    app.opener()
        .open_url(url, None::<&str>)
        .map_err(Error::other)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn install_errors_are_shown_as_text_and_cancel_reads_naturally() {
        // System authorization cancelled: give a sentence in the UI language instead of the
        // plugin's English error
        let cancelled = tauri_plugin_updater::Error::AuthenticationFailed;
        assert_eq!(
            install_error_message(&cancelled),
            "Authorization cancelled; you can try again later"
        );
        // Everything else keeps the plugin's original text
        assert_eq!(
            install_error_message(&tauri_plugin_updater::Error::DebInstallFailed),
            "Failed to install .deb package"
        );
    }

    #[test]
    fn release_notes_url_rejects_versions_that_change_the_path() {
        // The version number comes from the remote latest.json and the front end, and must not be
        // able to take the browser to another path on GitHub
        assert_eq!(
            release_notes_url("0.2.0").as_deref(),
            Some("https://github.com/yzhang2907/lackey/releases/tag/v0.2.0")
        );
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
