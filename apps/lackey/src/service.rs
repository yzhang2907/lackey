//! App state and the device service: start, stop, and sending it commands.

use std::path::PathBuf;
use std::sync::Mutex;

use lackey_i18n::tr;
use lackey_runtime::{Backends, Command, Config, Service};
use tauri::{AppHandle, Manager, State};

use crate::events::forward;
use crate::keymap::startup_keymap;
use crate::settings::load_settings;

/// App state: the device service and the config path.
pub(crate) struct App {
    pub(crate) service: Mutex<Option<Service>>,
    pub(crate) config_path: PathBuf,
}

pub(crate) fn config_path() -> PathBuf {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("lackey").join("keymap.json")
}

/// Start the device service from the current config file and settings; used at startup and after a
/// failed update install.
pub(crate) fn spawn_service(app: &AppHandle) -> Service {
    let config_path = &app.state::<App>().config_path;
    let settings = load_settings(config_path);
    let (keymap, startup_error) = startup_keymap(config_path);
    let handle = app.clone();
    Service::spawn(
        Config {
            keymap,
            dry_run: false,
            serial: None,
            idle_timeout: (settings.idle_minutes > 0)
                .then(|| std::time::Duration::from_secs(settings.idle_minutes * 60)),
            halo_timeout: std::time::Duration::from_secs(settings.halo.timeout_seconds),
            startup_error,
        },
        Backends::platform(),
        Box::new(move |event| forward(&handle, event)),
    )
}

/// Take out and stop the device thread (releases held keys and hands control back to the device).
/// Waits for the thread to finish.
pub(crate) fn stop_service(app: &AppHandle) {
    if let Some(service) = app
        .state::<App>()
        .service
        .lock()
        .ok()
        .and_then(|mut g| g.take())
    {
        service.stop();
    }
}

/// Quit: stop the device thread first, then exit the process. Both the tray's "Quit" and quitting
/// by closing the window go through here.
pub(crate) fn quit_app(app: &AppHandle) {
    stop_service(app);
    app.exit(0);
}

/// Hold the lock only while sending the command; waiting for the reply does not hold it, so fast
/// commands such as `snapshot` are not stalled by a device timeout.
fn send_command(state: &State<'_, App>, command: Command) -> Result<(), String> {
    let guard = state.service.lock().map_err(|e| e.to_string())?;
    let service = guard.as_ref().ok_or_else(service_not_running)?;
    if !service.send(command) {
        return Err(device_thread_stopped());
    }
    Ok(())
}

/// Send a command with a reply channel and wait; the caller must be an async command, so the wait
/// happens on a worker thread rather than the main thread.
pub(crate) fn ask<T: Send + 'static>(
    state: &State<'_, App>,
    make: impl FnOnce(std::sync::mpsc::Sender<T>) -> Command,
    secs: u64,
) -> Result<T, String> {
    let (tx, rx) = std::sync::mpsc::channel();
    send_command(state, make(tx))?;
    rx.recv_timeout(std::time::Duration::from_secs(secs))
        .map_err(|_| {
            tr!(
                "设备没有响应",
                "The device did not reply in time",
                "デバイスから応答がありませんでした"
            )
        })
}

/// Common error for commands when the device service is not up (or is restarting).
pub(crate) fn service_not_running() -> String {
    tr!(
        "Lackey 没连上设备，请重启 Lackey。",
        "Lackey is not talking to the device. Restart Lackey.",
        "デバイスと通信できていません。Lackey を再起動してください。"
    )
}

/// Common error when the device thread has exited and commands cannot be sent.
fn device_thread_stopped() -> String {
    tr!(
        "Lackey 和设备断开了，请重启 Lackey。",
        "Lackey stopped talking to the device. Restart Lackey.",
        "デバイスとの通信が止まりました。Lackey を再起動してください。"
    )
}
