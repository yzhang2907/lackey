//! Tray icon, tray menu, and showing the settings window.

use tauri::menu::{Menu, MenuItem};
use tauri::{AppHandle, Emitter, Manager};

use crate::events::UiEvent;
use crate::service::App;
use crate::settings::load_settings;
use crate::text;

/// Tray icon (sources in `icons/tray*.svg`). The macOS menu bar uses a template image that the
/// system tints for light and dark themes; other platforms use a small image with its own
/// terracotta disc, readable on both dark and light taskbars.
pub(crate) const TRAY_ICON: tauri::image::Image<'static> = if cfg!(target_os = "macos") {
    tauri::include_image!("icons/tray-template.png")
} else {
    tauri::include_image!("icons/tray.png")
};

/// Build the tray menu in the UI language; when `update` is a new version number, add an "Install
/// update" item.
pub(crate) fn build_tray_menu(
    app: &AppHandle,
    lang: text::Lang,
    update: Option<&str>,
) -> tauri::Result<Menu<tauri::Wry>> {
    let t = text::tray_text(lang);
    let open = MenuItem::with_id(app, "open", t.open, true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", t.quit, true, None::<&str>)?;
    match update {
        Some(version) => {
            let label = text::install_update_label(lang, version);
            let install = MenuItem::with_id(app, "install-update", label, true, None::<&str>)?;
            Menu::with_items(app, &[&open, &install, &quit])
        }
        None => Menu::with_items(app, &[&open, &quit]),
    }
}

/// Read the language from the settings and give the tray a new menu.
pub(crate) fn refresh_tray_menu(app: &AppHandle, update: Option<&str>) {
    let lang = text::resolve_lang(&load_settings(&app.state::<App>().config_path).lang);
    let Some(tray) = app.tray_by_id("tray") else {
        return;
    };
    match build_tray_menu(app, lang, update) {
        Ok(menu) => {
            if let Err(e) = tray.set_menu(Some(menu)) {
                eprintln!("could not update the tray menu: {e}");
            }
        }
        Err(e) => eprintln!("could not build the tray menu: {e}"),
    }
}

pub(crate) fn show_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.set_focus();
    }
}

/// Open the settings window at the "Updates" section: both the tray's "Install update" and clicking
/// the update notification go through here.
pub(crate) fn show_updates(app: &AppHandle) {
    show_main(app);
    if let Err(e) = app.emit("lackey", UiEvent::ShowUpdates) {
        eprintln!("[lackey] could not send showUpdates: {e}");
    }
}
