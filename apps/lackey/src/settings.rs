//! App settings (`settings.json`): types, merging, atomic writes, and the settings commands.

use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};

use lackey_i18n::tr;
use lackey_runtime::Command;
use serde::Serialize;
use tauri::{AppHandle, Manager, State};

use crate::error::Error;
use crate::service::App;
use crate::tray::refresh_tray_menu;
use crate::update;

#[derive(Serialize, serde::Deserialize, Clone, Copy, PartialEq, Debug)]
#[serde(rename_all = "lowercase")]
pub(crate) enum HaloPosition {
    Pointer,
    Center,
}

#[derive(Serialize, serde::Deserialize, Clone, Copy, PartialEq, Debug)]
#[serde(rename_all = "lowercase")]
enum HaloSize {
    Small,
    Medium,
    Large,
}

#[derive(Serialize, serde::Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase", default)]
pub(crate) struct HaloSettings {
    pub(crate) position: HaloPosition,
    pub(crate) timeout_seconds: u64,
    size: HaloSize,
}

impl Default for HaloSettings {
    fn default() -> Self {
        HaloSettings {
            position: HaloPosition::Pointer,
            timeout_seconds: 4,
            size: HaloSize::Medium,
        }
    }
}

impl HaloSettings {
    /// Outer diameter of the wheel in pixels: small / medium / large.
    pub(crate) fn size_px(&self) -> u32 {
        match self.size {
            HaloSize::Small => 280,
            HaloSize::Medium => 360,
            HaloSize::Large => 440,
        }
    }
}

#[derive(Serialize, serde::Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase", default)]
pub(crate) struct AppSettings {
    pub(crate) idle_minutes: u64,
    pub(crate) halo: HaloSettings,
    /// When Lackey starts, open the settings window (true) or show only the tray icon (false).
    pub(crate) show_window_on_start: bool,
    /// When the settings window closes, stay in the tray (true) or quit (false).
    pub(crate) close_to_tray: bool,
    /// UI language: `en` / `zh` / `ja`. Stored as a string; unknown values are treated as English
    /// and do not invalidate the other settings.
    pub(crate) lang: String,
    pub(crate) updates: UpdateSettings,
}

/// Settings for automatic updates.
#[derive(Serialize, serde::Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase", default)]
pub(crate) struct UpdateSettings {
    /// Whether to check for updates automatically.
    pub(crate) auto_check: bool,
    /// The version already notified about, to avoid repeated interruptions.
    pub(crate) notified_version: Option<String>,
}

impl Default for UpdateSettings {
    fn default() -> Self {
        UpdateSettings {
            auto_check: true,
            notified_version: None,
        }
    }
}

impl Default for AppSettings {
    fn default() -> Self {
        AppSettings {
            idle_minutes: 5,
            halo: HaloSettings::default(),
            show_window_on_start: true,
            close_to_tray: true,
            lang: "en".into(),
            updates: UpdateSettings::default(),
        }
    }
}

/// Deep merge: keys present in the patch overwrite, the rest are kept (including keys this version
/// does not know).
fn deep_merge(base: &mut serde_json::Value, patch: &serde_json::Value) {
    match (base, patch) {
        (serde_json::Value::Object(b), serde_json::Value::Object(p)) => {
            for (k, v) in p {
                deep_merge(b.entry(k.clone()).or_insert(serde_json::Value::Null), v);
            }
        }
        (b, p) => *b = p.clone(),
    }
}

fn merge_settings(
    mut current: serde_json::Value,
    patch: &serde_json::Value,
) -> Result<AppSettings, Error> {
    if !current.is_object() {
        current = serde_json::json!({});
    }
    deep_merge(&mut current, patch);
    let settings: AppSettings = serde_json::from_value(current)
        .map_err(|e| Error::failed(tr!("The settings are not valid: {e}"), e))?;
    if !(1..=60).contains(&settings.halo.timeout_seconds) {
        return Err(Error::Rejected(tr!("The halo must close after 1 to 60 s")));
    }
    if settings.idle_minutes > 1440 {
        return Err(Error::Rejected(tr!(
            "Idle time can be at most 1440 minutes"
        )));
    }
    Ok(settings)
}

fn settings_path(config_path: &std::path::Path) -> PathBuf {
    config_path.with_file_name("settings.json")
}

/// The raw JSON (keeps keys this version does not know); an empty object when it cannot be read.
fn load_settings_value(config_path: &std::path::Path) -> serde_json::Value {
    std::fs::read(settings_path(config_path))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_else(|| serde_json::json!({}))
}

pub(crate) fn load_settings(config_path: &std::path::Path) -> AppSettings {
    merge_settings(load_settings_value(config_path), &serde_json::json!({})).unwrap_or_default()
}

/// Every read-modify-write of settings.json (`set_settings` from the settings page, recording the
/// notified version) must take this lock first; otherwise both sides could read the old file and
/// write their own copy, losing the change written first (such as the language or the automatic
/// check switch). Hold it only around the file reads and writes themselves: never across an await,
/// and never while rebuilding the tray.
static SETTINGS_IO: Mutex<()> = Mutex::new(());

/// Merge a piece of settings into settings.json and write it back, with the whole read-modify-write
/// inside `SETTINGS_IO`; returns the merged settings. If validation fails, the file is not written
/// and an error is returned.
pub(crate) fn patch_settings(
    config_path: &std::path::Path,
    patch: &serde_json::Value,
) -> Result<AppSettings, Error> {
    // The lock only holds a (), so keep using it even when poisoned
    let _io = SETTINGS_IO.lock().unwrap_or_else(PoisonError::into_inner);
    let settings = merge_settings(load_settings_value(config_path), patch)?;
    save_settings(config_path, &settings)?;
    Ok(settings)
}

/// Write the settings back to the file, merging them into the raw JSON first so unknown keys are
/// not lost. The caller must hold `SETTINGS_IO` (see `patch_settings`).
fn save_settings(config_path: &std::path::Path, settings: &AppSettings) -> Result<(), Error> {
    let path = settings_path(config_path);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut raw = load_settings_value(config_path);
    deep_merge(&mut raw, &serde_json::to_value(settings)?);
    // Write a temporary file in the same directory, then rename it into place: readers that take no
    // lock only ever see the old file or the new one, never a half-written one. Writes are already
    // serialized by `SETTINGS_IO`, so a fixed temporary file name is enough.
    let tmp = path.with_extension("json.tmp");
    let bytes = serde_json::to_vec_pretty(&raw)?;
    std::fs::write(&tmp, bytes)
        .and_then(|()| std::fs::rename(&tmp, &path))
        .map_err(|e| {
            let _ = std::fs::remove_file(&tmp);
            e.into()
        })
}

#[tauri::command]
pub(crate) fn get_settings(state: State<'_, App>) -> AppSettings {
    load_settings(&state.config_path)
}

/// Merge a piece of settings (overwriting only the given keys), write the file and apply it
/// immediately. When the device service is absent (for example while an update is being installed),
/// only save: the service picks it up from the file on its next start. This does not count as a
/// failure, so the settings page does not flip back a value that was saved.
#[tauri::command]
pub(crate) fn set_settings(
    app: AppHandle,
    state: State<'_, App>,
    patch: serde_json::Value,
) -> Result<AppSettings, Error> {
    // A validation failure is reported directly and leaves the file alone; the lock is released at
    // the end of this step and is not held while the tray is rebuilt below
    let settings = patch_settings(&state.config_path, &patch)?;
    // The language changed: switch the backend messages at once and rebuild the tray menu, keeping
    // the "Install update" item when an update can be installed.
    if patch.get("lang").is_some() {
        lackey_i18n::set(lackey_i18n::resolve(&settings.lang));
        let available = app.state::<update::Updates>().available_version();
        refresh_tray_menu(&app, available.as_deref());
    }
    let guard = state.service.lock()?;
    let Some(service) = guard.as_ref() else {
        return Ok(settings);
    };
    let idle = (settings.idle_minutes > 0)
        .then(|| std::time::Duration::from_secs(settings.idle_minutes * 60));
    if !service.send(Command::SetIdleTimeout(idle))
        || !service.send(Command::SetHaloTimeout(std::time::Duration::from_secs(
            settings.halo.timeout_seconds,
        )))
    {
        return Err(Error::Rejected(tr!(
            "The setting was saved. Restart Lackey to use it."
        )));
    }
    Ok(settings)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_default_close_to_tray_and_merge_keeps_it() {
        let s = AppSettings::default();
        assert!(s.close_to_tray);
        let merged: AppSettings =
            serde_json::from_value(serde_json::json!({ "idleMinutes": 3 })).unwrap();
        assert!(merged.close_to_tray, "missing fields use the default");
        let off: AppSettings =
            serde_json::from_value(serde_json::json!({ "closeToTray": false })).unwrap();
        assert!(!off.close_to_tray);
    }

    #[test]
    fn the_window_opens_on_start_unless_turned_off() {
        let settings = |v| merge_settings(v, &serde_json::json!({})).unwrap();
        assert!(settings(serde_json::json!({ "idleMinutes": 3 })).show_window_on_start);
        assert!(!settings(serde_json::json!({ "showWindowOnStart": false })).show_window_on_start);
    }

    #[test]
    fn settings_merge_keeps_unknown_and_defaults() {
        let old: serde_json::Value = serde_json::json!({ "idleMinutes": 10, "future": true });
        let patch = serde_json::json!({ "halo": { "size": "large" } });
        let merged = merge_settings(old, &patch).unwrap();
        assert_eq!(merged.idle_minutes, 10);
        assert_eq!(merged.halo.size, HaloSize::Large);
        assert_eq!(
            merged.halo.timeout_seconds, 4,
            "missing sections use the default"
        );
        assert_eq!(merged.halo.position, HaloPosition::Pointer);
        let json = serde_json::to_value(&merged).unwrap();
        assert_eq!(json["halo"]["size"], "large");
        assert_eq!(json["halo"]["timeoutSeconds"], 4);
        assert!(
            merge_settings(
                serde_json::json!({}),
                &serde_json::json!({ "halo": { "timeoutSeconds": 0 } })
            )
            .is_err()
        );
        assert_eq!(HaloSettings::default().size_px(), 360);
    }

    #[test]
    fn old_settings_files_keep_their_values_and_gain_defaults() {
        let merged = merge_settings(
            serde_json::json!({ "idleMinutes": 10, "lang": "fr" }),
            &serde_json::json!({}),
        )
        .unwrap();
        assert_eq!(merged.idle_minutes, 10);
        assert_eq!(lackey_i18n::resolve(&merged.lang), lackey_i18n::Lang::En);
        assert!(merged.updates.auto_check);
        assert_eq!(merged.updates.notified_version, None);
        let off = merge_settings(
            serde_json::json!({}),
            &serde_json::json!({ "updates": { "autoCheck": false } }),
        )
        .unwrap();
        assert!(!off.updates.auto_check);
        assert_eq!(
            serde_json::to_value(&off).unwrap()["updates"]["notifiedVersion"],
            serde_json::Value::Null
        );
    }

    #[test]
    fn readers_never_see_a_half_written_settings_file() {
        // The paths that read settings (tray, background checks, restarting the device service)
        // take no lock: a write must replace the file as a whole, so a reader gets either the old
        // file or the new one, never an empty or half-written one.
        let dir = std::env::temp_dir().join(format!(
            "lackey-settings-atomic-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let config = dir.join("keymap.json");
        patch_settings(&config, &serde_json::json!({ "idleMinutes": 1 })).unwrap();
        let path = settings_path(&config);
        let stop = std::sync::atomic::AtomicBool::new(false);
        let torn = std::thread::scope(|s| {
            s.spawn(|| {
                for i in 2..=400u64 {
                    patch_settings(&config, &serde_json::json!({ "idleMinutes": i % 1000 }))
                        .unwrap();
                }
                stop.store(true, std::sync::atomic::Ordering::SeqCst);
            });
            let reader = s.spawn(|| {
                let mut torn = 0u32;
                while !stop.load(std::sync::atomic::Ordering::SeqCst) {
                    let bytes = std::fs::read(&path).unwrap_or_default();
                    if serde_json::from_slice::<serde_json::Value>(&bytes).is_err() {
                        torn += 1;
                    }
                }
                torn
            });
            reader.join().unwrap()
        });
        let leftovers: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| n != "settings.json")
            .collect();
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(torn, 0, "read an empty or half-written settings.json");
        assert!(
            leftovers.is_empty(),
            "temporary files left behind: {leftovers:?}"
        );
    }

    #[test]
    fn concurrent_settings_patches_do_not_lose_each_other() {
        // Two read-modify-write paths (settings page, recording the notified version) writing at
        // once: each must build on the latest file, so that both sides' last changes survive, and
        // so do unknown keys.
        let dir = std::env::temp_dir().join(format!(
            "lackey-settings-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let config = dir.join("keymap.json");
        std::fs::write(settings_path(&config), r#"{ "future": 1 }"#).unwrap();
        const ROUNDS: u64 = 200;
        std::thread::scope(|s| {
            s.spawn(|| {
                for i in 1..=ROUNDS {
                    patch_settings(&config, &serde_json::json!({ "idleMinutes": i })).unwrap();
                }
            });
            s.spawn(|| {
                for i in 1..=ROUNDS {
                    let patch =
                        serde_json::json!({ "updates": { "notifiedVersion": format!("0.0.{i}") } });
                    patch_settings(&config, &patch).unwrap();
                }
            });
        });
        let raw = load_settings_value(&config);
        let settings = load_settings(&config);
        // Validation failure: an error, and the file is untouched
        let rejected = patch_settings(&config, &serde_json::json!({ "idleMinutes": 99999 }));
        let after = load_settings_value(&config);
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(settings.idle_minutes, ROUNDS);
        assert_eq!(
            settings.updates.notified_version.as_deref(),
            Some(format!("0.0.{ROUNDS}").as_str())
        );
        assert_eq!(raw["future"], 1);
        assert!(rejected.is_err());
        assert_eq!(after, raw);
    }
}
