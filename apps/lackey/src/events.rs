//! Events forwarded from the device service to the windows, and showing the halo window.

use lackey_runtime::Event;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::service::App;
use crate::settings::{load_settings, HaloPosition};

#[derive(Serialize, Clone)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub(crate) enum UiEvent {
    Connected,
    Disconnected,
    Key {
        control: u8,
        name: String,
        pressed: bool,
        at: f64,
    },
    Battery {
        percent: Option<u8>,
        millivolts: u16,
        charging: Option<bool>,
    },
    HaloShow {
        halo: lackey_host::Halo,
        selected: usize,
        /// Outer diameter of the wheel in pixels.
        size: u32,
    },
    HaloSelect {
        selected: usize,
    },
    HaloHide,
    Error {
        text: String,
    },
    Paused,
    Resumed,
    Stopped,
    Layers {
        active: Vec<u8>,
    },
    /// The runtime switched keymaps; the UI reads it again.
    KeymapChanged,
    /// Tray "Install update": the settings window jumps to the "Updates" section of the settings
    /// page.
    ShowUpdates,
}

/// With `LACKEY_DEBUG=1`, print every key event and gesture transition to stderr (for
/// troubleshooting).
fn debug_log() -> bool {
    std::env::var_os("LACKEY_DEBUG").is_some()
}

/// The wheel window has a hint line below the ring.
const HALO_HINT_HEIGHT: u32 = 28;

/// Top-left corner of the wheel window in physical coordinates: the pointer (physical pixels) minus
/// half of the window's logical size × scale, never past the top-left corner of the screen.
fn halo_window_origin(cursor_x: f64, cursor_y: f64, size: u32, scale: f64) -> (f64, f64) {
    let half = f64::from(size) * scale / 2.0;
    ((cursor_x - half).max(0.0), (cursor_y - half).max(0.0))
}

pub(crate) fn forward(app: &AppHandle, event: Event) {
    let ui = match event {
        Event::Connected => UiEvent::Connected,
        Event::Disconnected => UiEvent::Disconnected,
        Event::Key(e, at) => {
            if debug_log() {
                eprintln!(
                    "[lackey] key event: {} pressed={} at={at:.3}",
                    e.control.name(),
                    e.pressed
                );
            }
            UiEvent::Key {
                control: e.control.index(),
                name: e.control.name().to_string(),
                pressed: e.pressed,
                at,
            }
        }
        Event::Transitions(ts) => {
            if debug_log() {
                eprintln!("[lackey] gesture transitions: {ts:?}");
            }
            return;
        }
        Event::Battery(b) => UiEvent::Battery {
            percent: b.percent,
            millivolts: b.millivolts,
            charging: b.charging,
        },
        Event::HaloShow(halo, selected) => {
            let settings = load_settings(&app.state::<App>().config_path);
            let size = settings.halo.size_px();
            if let Some(w) = app.get_webview_window("halo") {
                // The size is in CSS pixels of the web page = logical pixels; the pointer position
                // is in physical pixels, so convert by the scale factor.
                let _ = w.set_size(tauri::LogicalSize::new(
                    f64::from(size),
                    f64::from(size + HALO_HINT_HEIGHT),
                ));
                let scale = w.scale_factor().unwrap_or(1.0);
                // Appear around the mouse pointer if so configured; use the center of the screen
                // when the pointer position is unavailable or the setting is centered.
                let placed = settings.halo.position == HaloPosition::Pointer
                    && match app.cursor_position() {
                        Ok(pos) => {
                            let (x, y) = halo_window_origin(pos.x, pos.y, size, scale);
                            w.set_position(tauri::PhysicalPosition::new(x, y)).is_ok()
                        }
                        Err(_) => false,
                    };
                if !placed {
                    let _ = w.center();
                }
                let _ = w.show();
            }
            UiEvent::HaloShow {
                halo,
                selected,
                size,
            }
        }
        Event::HaloSelect(selected) => UiEvent::HaloSelect { selected },
        Event::HaloHide => {
            if let Some(w) = app.get_webview_window("halo") {
                let _ = w.hide();
            }
            UiEvent::HaloHide
        }
        Event::Error(text) => {
            eprintln!("[lackey] runtime error: {text}");
            UiEvent::Error { text }
        }
        Event::Paused => {
            eprintln!("[lackey] idle, control handed back");
            UiEvent::Paused
        }
        Event::Resumed => {
            eprintln!("[lackey] device activity, taking control again");
            UiEvent::Resumed
        }
        Event::Stopped => UiEvent::Stopped,
        Event::Layers(active) => {
            if debug_log() {
                eprintln!("[lackey] active layers: {active:?}");
            }
            UiEvent::Layers { active }
        }
        Event::KeymapChanged => UiEvent::KeymapChanged,
    };
    let _ = app.emit("lackey", ui);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn halo_window_origin_uses_physical_pixels_for_logical_size() {
        // 2× scale: a window of 360 logical px is 720 px wide in physical coordinates, centered on
        // the pointer.
        assert_eq!(halo_window_origin(1000.0, 800.0, 360, 2.0), (640.0, 440.0));
        assert_eq!(
            halo_window_origin(100.0, 50.0, 360, 1.0),
            (0.0, 0.0),
            "the top-left corner is clamped to 0"
        );
    }

    #[test]
    fn payloadless_events_match_the_frontend_contract() {
        assert_eq!(
            serde_json::to_value(UiEvent::ShowUpdates).unwrap(),
            serde_json::json!({ "kind": "showUpdates" })
        );
        assert_eq!(
            serde_json::to_value(UiEvent::KeymapChanged).unwrap(),
            serde_json::json!({ "kind": "keymapChanged" })
        );
    }
}
