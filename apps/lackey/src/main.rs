//! Lackey desktop app: tray, settings window, halo overlay. All device logic runs in the
//! `lackey-runtime` thread.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![deny(unsafe_code)]

mod audio;
mod autostart;
mod device;
mod device_keys;
mod error;
mod events;
mod keymap;
mod logging;
mod service;
mod settings;
#[cfg(test)]
mod tests;
mod tray;
mod update;

use std::sync::Mutex;

use tauri::Manager;
use tauri::tray::{TrayIconBuilder, TrayIconEvent};
use tauri_plugin_notification::NotificationExt;

use service::{App, config_path, quit_app, spawn_service};
use settings::load_settings;
use tray::{TRAY_ICON, build_tray_menu, show_main, show_updates};

fn main() {
    // WebKitGTK's DMA-BUF renderer shows a blank window on NVIDIA; turn it off unless it was set
    // explicitly.
    #[cfg(target_os = "linux")]
    if std::env::var_os("WEBKIT_DISABLE_DMABUF_RENDERER").is_none() {
        // SAFETY: this is the start of main, before any other thread exists that could read the
        // environment at the same time.
        #[allow(unsafe_code)]
        unsafe {
            std::env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1");
        }
    }
    tauri::Builder::default()
        .manage(App {
            service: Mutex::new(None),
            config_path: config_path(),
        })
        .manage(update::Updates::default())
        .plugin(logging::plugin())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            device::snapshot,
            keymap::get_keymap,
            keymap::validate_keymap,
            keymap::list_windows,
            keymap::save_keymap,
            device_keys::read_device_keys,
            device::device_info,
            device::set_lighting,
            autostart::get_autostart,
            autostart::set_autostart,
            device_keys::write_device_keys,
            settings::get_settings,
            settings::set_settings,
            keymap::import_keymap,
            keymap::export_keymap,
            keymap::load_default_keymap,
            keymap::keymap_from_device,
            audio::set_default_audio_input,
            device::power_info,
            device::set_sleep_delay,
            device::set_standby_delay,
            device::set_noise_reduction,
            update::update_status,
            update::check_update,
            update::install_update,
            update::open_release_notes
        ])
        .setup(|app| {
            // macOS: show only the menu bar icon, without a Dock or Cmd-Tab entry.
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);
            // Backend messages (errors, status) follow the UI language; set it before starting the
            // device service, so that errors reported right at startup are in the right language
            // too
            let settings = load_settings(&app.state::<App>().config_path);
            lackey_i18n::set(lackey_i18n::resolve(&settings.lang));
            let service = spawn_service(app.handle());
            *app.state::<App>().service.lock().expect("state lock") = Some(service);

            let menu = build_tray_menu(app.handle(), None)?;
            TrayIconBuilder::with_id("tray")
                .icon(TRAY_ICON)
                .icon_as_template(cfg!(target_os = "macos"))
                .tooltip("Lackey")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id().as_ref() {
                    "open" => show_main(app),
                    "install-update" => show_updates(app),
                    "quit" => quit_app(app),
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: tauri::tray::MouseButton::Left,
                        ..
                    } = event
                    {
                        show_main(tray.app_handle());
                    }
                })
                .build(app)?;
            // Clicking the update notification (the only kind the app sends) does the same as the
            // tray's "Install update". The plugin only reports clicks for notifications sent after
            // registration, so register before the background checks start; on platforms that do
            // not report clicks, the notification still shows and clicking it simply does nothing.
            let handle = app.handle().clone();
            if let Err(e) = app.notification().on_action(move |action| {
                if action.action_id() == "tap" {
                    show_updates(&handle);
                }
            }) {
                log::warn!("could not register the notification click callback: {e}");
            }
            // Start the background checks only after the tray is built, so there is a tray to
            // update when a new version is found.
            update::spawn_loop(app.handle().clone());
            if settings.show_window_on_start {
                show_main(app.handle());
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            // Closing the settings window: stay in the tray (just hide) or quit, depending on the
            // setting.
            if let tauri::WindowEvent::CloseRequested { api, .. } = event
                && window.label() == "main"
            {
                let close_to_tray = load_settings(&window.state::<App>().config_path).close_to_tray;
                if close_to_tray {
                    api.prevent_close();
                    let _ = window.hide();
                } else {
                    quit_app(window.app_handle());
                }
            }
        })
        .build(tauri::generate_context!())
        .expect("Lackey failed to start")
        .run(|_app, _event| {
            // macOS: opening Lackey while it is already running shows the window.
            #[cfg(target_os = "macos")]
            if let tauri::RunEvent::Reopen { .. } = _event {
                show_main(_app);
            }
        });
}
