//! The keymap file: load, validate, save, import, export, and the commands around it.

use std::path::{Path, PathBuf};

use lackey_host::{HostKeymap, HostProfile};
use lackey_i18n::tr;
use lackey_runtime::Command;
use tauri::{AppHandle, State};

use crate::service::{ask, service_not_running, App};

fn load_keymap(path: &std::path::Path) -> Result<Option<HostKeymap>, String> {
    let bytes = match std::fs::read(path) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.to_string()),
    };
    match HostProfile::from_json(&bytes) {
        Ok(profile) => Ok(Some(profile.keymap)),
        Err(_) => HostKeymap::from_json(&bytes)
            .map(Some)
            .map_err(|e| e.to_string()),
    }
}

#[tauri::command]
pub(crate) fn get_keymap(state: State<'_, App>) -> Result<serde_json::Value, String> {
    let guard = state.service.lock().map_err(|e| e.to_string())?;
    let service = guard.as_ref().ok_or_else(service_not_running)?;
    let map = service.snapshot().keymap.ok_or_else(|| {
        tr!(
            "还没有读到键位，正在等接收器",
            "No keymap yet (waiting for the receiver)",
            "まだキーマップがありません（レシーバーの接続待ち）"
        )
    })?;
    let bytes = map.to_json().map_err(|e| e.to_string())?;
    serde_json::from_slice(&bytes).map_err(|e| e.to_string())
}

/// Current list of top-level windows for the APP editor to pick from; when it is unavailable or
/// incomplete, `error` gives the reason instead of failing. The X11 round trips are synchronous, so
/// they run on the blocking thread pool rather than tying up an async runtime worker.
#[tauri::command]
pub(crate) async fn list_windows() -> lackey_wm::WindowList {
    tauri::async_runtime::spawn_blocking(lackey_wm::list_windows)
        .await
        .unwrap_or_else(|e| lackey_wm::WindowList {
            windows: Vec::new(),
            error: Some(e.to_string()),
        })
}

/// Validate only, without saving, so the UI can show errors before saving.
#[tauri::command]
pub(crate) fn validate_keymap(keymap: serde_json::Value) -> Result<(), String> {
    let bytes = serde_json::to_vec(&keymap).map_err(|e| e.to_string())?;
    HostKeymap::from_json(&bytes)
        .map(|_| ())
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub(crate) fn save_keymap(state: State<'_, App>, keymap: serde_json::Value) -> Result<(), String> {
    let bytes = serde_json::to_vec(&keymap).map_err(|e| e.to_string())?;
    let map = HostKeymap::from_json(&bytes).map_err(|e| e.to_string())?;
    for c in &map.controls {
        eprintln!(
            "[lackey] saving keymap: control {} press = {:?}",
            c.index,
            c.effective_press()
        );
    }
    install_keymap(&state, map).map(|_| ())
}

/// Read the keymap file at startup. If it cannot be read, use the device table and return the error
/// for the UI to show.
pub(crate) fn startup_keymap(path: &Path) -> (Option<HostKeymap>, Option<String>) {
    match load_keymap(path) {
        Ok(map) => (map, None),
        Err(e) => {
            eprintln!("could not read the config, using the device table: {e}");
            let path = path.display();
            (
                None,
                Some(tr!(
                    "启动时没能读取键位文件 {path}：{e}。会先用设备里保存的按键。原文件没有改动，保存新键位时会先备份。",
                    "Could not read the keymap file {path} at startup: {e}. Lackey will use the keys stored on the device for now. The file was not changed, and Lackey makes a backup of it when you save a new keymap.",
                    "起動時にキーマップファイル {path} を読み込めませんでした：{e}。ひとまずデバイスに保存されたキーを使います。元のファイルは変更していません。新しいキーマップを保存するときは、先にバックアップを作成します。"
                )),
            )
        }
    }
}

/// Write a validated keymap to the config file (normalized JSON; the version number is determined
/// by the content) and send it to the runtime; save, import, load defaults and generate from device
/// all go through here.
fn install_keymap(state: &App, map: HostKeymap) -> Result<serde_json::Value, String> {
    // Make sure the service is still there before writing to disk, to avoid the half-failure "file
    // replaced, runtime not" as far as possible.
    let guard = state.service.lock().map_err(|e| e.to_string())?;
    let service = guard.as_ref().ok_or_else(|| {
        tr!(
            "Lackey 没连上设备，文件没有改动。请重启 Lackey。",
            "Lackey is not talking to the device, so the file was not changed. Restart Lackey.",
            "デバイスと通信できていないため、ファイルは変更していません。Lackey を再起動してください。"
        )
    })?;
    let normalized = write_keymap_file(&state.config_path, &map)?;
    if !service.send(Command::SetKeymap(map)) {
        return Err(tr!(
            "文件已替换，重启 Lackey 后生效。",
            "The file was replaced. Restart Lackey to use it.",
            "ファイルを置き換えました。反映するには Lackey を再起動してください。"
        ));
    }
    Ok(normalized)
}

/// Write the keymap as the config file (normalized, indented JSON) and return the normalized
/// content. Before writing, parse the bytes to be written by the same rules used to read the file,
/// and do not write if they cannot be read back; if the existing file is unreadable, back it up
/// before overwriting.
fn write_keymap_file(path: &Path, map: &HostKeymap) -> Result<serde_json::Value, String> {
    let normalized: serde_json::Value =
        serde_json::from_slice(&map.to_json().map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
    let pretty = serde_json::to_vec_pretty(&normalized).map_err(|e| e.to_string())?;
    HostKeymap::from_json(&pretty).map_err(|e| e.to_string())?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    if load_keymap(path).is_err() {
        backup_unreadable_keymap(path)?;
    }
    std::fs::write(path, pretty).map_err(|e| {
        let path = path.display();
        tr!(
            "写入 {path} 失败：{e}",
            "Could not write {path}: {e}",
            "{path} に書き込めませんでした：{e}"
        )
    })?;
    Ok(normalized)
}

/// Copy the unreadable keymap file to `keymap.json.unreadable-<seconds>` (with a sequence number on
/// a name clash) and return the backup path. A failed copy is an error, and the caller then does
/// not overwrite the original file.
fn backup_unreadable_keymap(path: &Path) -> Result<PathBuf, String> {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let name = path
        .file_name()
        .map_or_else(|| "keymap.json".into(), |n| n.to_string_lossy());
    let fail = |e: std::io::Error| {
        let path = path.display();
        tr!(
            "{path} 读不了，备份也失败了，所以没有覆盖：{e}",
            "{path} could not be read or backed up, so it was not overwritten: {e}",
            "{path} を読み込めず、バックアップもできなかったため、上書きしませんでした：{e}"
        )
    };
    let bytes = std::fs::read(path).map_err(fail)?;
    for n in 0u32.. {
        let backup = path.with_file_name(match n {
            0 => format!("{name}.unreadable-{secs}"),
            n => format!("{name}.unreadable-{secs}-{n}"),
        });
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create_new(true);
        // Make the backup readable only by the owner: the original may have been restricted to its
        // owner, and the backup must not be more open than it.
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        match options.open(&backup) {
            Ok(mut file) => {
                use std::io::Write;
                file.write_all(&bytes).map_err(fail)?;
                eprintln!(
                    "[lackey] unreadable keymap file backed up to {}",
                    backup.display()
                );
                return Ok(backup);
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(fail(e)),
        }
    }
    unreachable!("ran out of backup file names")
}

/// Import a keymap file: pick JSON in a dialog → validate in Rust → replace the config file and
/// send it to the runtime. Returns `None` when cancelled.
#[tauri::command]
pub(crate) async fn import_keymap(
    app: AppHandle,
    state: State<'_, App>,
) -> Result<Option<serde_json::Value>, String> {
    use tauri_plugin_dialog::DialogExt;
    let handle = app.clone();
    let picked = tauri::async_runtime::spawn_blocking(move || {
        handle
            .dialog()
            .file()
            .add_filter("JSON", &["json"])
            .blocking_pick_file()
    })
    .await
    .map_err(|e| e.to_string())?;
    let Some(file) = picked else { return Ok(None) };
    let path = file.into_path().map_err(|e| e.to_string())?;
    let size = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
    if size > 1 << 20 {
        let path = path.display();
        return Err(tr!(
            "{path} 太大（{size} 字节），应该不是键位文件",
            "{path} is too large ({size} bytes) to be a keymap file",
            "{path} はキーマップファイルとしては大きすぎます（{size} バイト）"
        ));
    }
    let bytes = std::fs::read(&path).map_err(|e| {
        let path = path.display();
        tr!(
            "读取 {path} 失败：{e}",
            "Could not read {path}: {e}",
            "{path} を読み込めませんでした：{e}"
        )
    })?;
    let map = HostKeymap::from_json(&bytes).map_err(|e| e.to_string())?;
    install_keymap(&state, map).map(Some)
}

/// Export the keymap file: save dialog → copy the current config file as is. Returns `None` when
/// cancelled.
#[tauri::command]
pub(crate) async fn export_keymap(
    app: AppHandle,
    state: State<'_, App>,
) -> Result<Option<String>, String> {
    use tauri_plugin_dialog::DialogExt;
    let handle = app.clone();
    let picked = tauri::async_runtime::spawn_blocking(move || {
        handle
            .dialog()
            .file()
            .add_filter("JSON", &["json"])
            .set_file_name("keymap.json")
            .blocking_save_file()
    })
    .await
    .map_err(|e| e.to_string())?;
    let Some(file) = picked else { return Ok(None) };
    let target = file.into_path().map_err(|e| e.to_string())?;
    if !state.config_path.exists() {
        return Err(tr!(
            "还没有键位文件，请先在「键位」页保存一次",
            "No keymap file yet: save once on the Keymap page first",
            "まだキーマップファイルがありません。先に「キーマップ」画面で一度保存してください"
        ));
    }
    std::fs::copy(&state.config_path, &target).map_err(|e| {
        let path = target.display();
        tr!(
            "写入 {path} 失败：{e}",
            "Could not write {path}: {e}",
            "{path} に書き込めませんでした：{e}"
        )
    })?;
    Ok(Some(target.display().to_string()))
}

/// Replace the current file with the host mapping of the six factory keys.
#[tauri::command]
pub(crate) fn load_default_keymap(state: State<'_, App>) -> Result<serde_json::Value, String> {
    install_keymap(&state, HostKeymap::default_keymap())
}

/// Read the device's six-slot table and replace the current file with a base mapping generated from
/// it.
#[tauri::command]
pub(crate) async fn keymap_from_device(state: State<'_, App>) -> Result<serde_json::Value, String> {
    let replies = ask(&state, Command::ReadKeys, 12)??;
    let bindings: Vec<(u8, Vec<lackey_host::KeyEntry>)> = replies
        .into_iter()
        .map(|r| {
            (
                r.index,
                r.entries
                    .iter()
                    .map(|e| lackey_host::KeyEntry {
                        kind: e.kind.byte(),
                        code: e.code,
                    })
                    .collect(),
            )
        })
        .collect();
    let map = HostKeymap::from_device_bindings(&bindings).map_err(|e| e.to_string())?;
    install_keymap(&state, map)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validate_keymap_accepts_examples_and_rejects_bad_shapes() {
        let good: serde_json::Value =
            serde_json::from_str(include_str!("../../../docs/examples/halo-menu.json")).unwrap();
        assert!(validate_keymap(good.clone()).is_ok());
        let mut bad = good.clone();
        bad["controls"].as_array_mut().unwrap().pop();
        assert!(validate_keymap(bad).is_err());
        let mut hold_on_double = good;
        hold_on_double["controls"][0]["doublePressBehavior"] = "hold".into();
        assert!(validate_keymap(hold_on_double).is_err());
    }

    /// A fresh temporary directory for each test.
    fn scratch_dir(tag: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "lackey-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// A real keymap file from a Linux machine in 2026-11: 34 KB indented, 8.6 KB of content.
    const PRETTY_34K: &[u8] =
        include_bytes!("../../../crates/host/tests/fixtures/keymap-pretty-34k.json");

    fn fixture_keymap() -> super::HostKeymap {
        // Compact it before parsing, so the fixture itself is not affected by the file size check.
        let value: serde_json::Value = serde_json::from_slice(PRETTY_34K).unwrap();
        super::HostKeymap::from_json(&serde_json::to_vec(&value).unwrap()).unwrap()
    }

    fn other_files(dir: &std::path::Path) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| n != "keymap.json")
            .collect();
        names.sort();
        names
    }

    #[test]
    fn saved_keymap_loads_after_restart() {
        // A file written by saving must read back unchanged at the next startup, even when
        // indentation takes it past 32 KiB.
        let dir = scratch_dir("keymap-reload");
        let path = dir.join("keymap.json");
        let map = fixture_keymap();
        super::write_keymap_file(&path, &map).unwrap();
        let size = std::fs::metadata(&path).unwrap().len();
        let loaded = super::load_keymap(&path);
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(
            size > 32 * 1024,
            "the written file is only {size} bytes, too small to exercise the indentation problem"
        );
        let loaded =
            loaded.expect("the next startup should be able to read back the keymap just saved");
        assert!(
            loaded == Some(map),
            "the keymap read back differs from the one saved"
        );
    }

    /// Two macros of 32 steps with 24 keys each: they pass validation but exceed 32 KiB even when
    /// written compactly.
    fn oversized_keymap() -> super::HostKeymap {
        use lackey_host::{KeyEntry, MacroStep, NamedHostAction};
        let step = MacroStep::Keyboard((4..28).map(KeyEntry::new).collect());
        let mut map = super::HostKeymap::default_keymap();
        for slot in 0..2u8 {
            map.action_library.push(NamedHostAction {
                id: format!("00000000-0000-4000-8000-{slot:012}"),
                name: format!("Macro {slot}"),
                slot,
                action: lackey_host::HostAction::Macro(vec![step.clone(); 32]),
            });
        }
        assert!(map.to_json().unwrap().len() > 32 * 1024);
        map
    }

    #[test]
    fn keymap_that_could_not_be_read_back_is_not_written() {
        // Content that could not be read back at the next startup: an error, and the original file
        // is untouched.
        let dir = scratch_dir("keymap-oversized");
        let path = dir.join("keymap.json");
        super::write_keymap_file(&path, &fixture_keymap()).unwrap();
        let before = std::fs::read(&path).unwrap();
        let result = super::write_keymap_file(&path, &oversized_keymap());
        let after = std::fs::read(&path).unwrap();
        let others = other_files(&dir);
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(
            result.is_err(),
            "a keymap over the limit should not be written"
        );
        assert!(after == before, "the original file was modified");
        assert!(others.is_empty(), "extra files left behind: {others:?}");
    }

    #[test]
    fn overwriting_an_unreadable_keymap_keeps_a_backup() {
        // The existing file is unreadable (the app switched to the device keymap at startup): back
        // it up before saving rather than overwriting it.
        let dir = scratch_dir("keymap-backup");
        let path = dir.join("keymap.json");
        std::fs::write(&path, b"{ not json").unwrap();
        let map = super::HostKeymap::default_keymap();
        super::write_keymap_file(&path, &map).unwrap();
        let others = other_files(&dir);
        let backups: Vec<Vec<u8>> = others
            .iter()
            .map(|n| std::fs::read(dir.join(n)).unwrap())
            .collect();
        let loaded = super::load_keymap(&path);
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(others.len(), 1, "{others:?}");
        assert!(
            others[0].starts_with("keymap.json.unreadable-"),
            "{others:?}"
        );
        assert_eq!(backups[0], b"{ not json");
        assert!(loaded == Ok(Some(map)), "the new file cannot be read back");
    }

    #[test]
    fn unreadable_keymap_at_startup_is_reported() {
        // The keymap file cannot be read at startup: use the device table and give the UI an error
        // containing the path, instead of only logging it.
        let dir = scratch_dir("keymap-startup");
        let path = dir.join("keymap.json");
        let missing = super::startup_keymap(&path);
        std::fs::write(&path, b"{ not json").unwrap();
        let broken = super::startup_keymap(&path);
        let map = super::HostKeymap::default_keymap();
        super::write_keymap_file(&path, &map).unwrap();
        let good = super::startup_keymap(&path);
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(missing == (None, None), "a missing file is not an error");
        assert!(broken.0.is_none());
        let error = broken
            .1
            .expect("an unreadable file should report an error to the UI");
        assert!(error.contains(&path.display().to_string()), "{error}");
        assert!(good == (Some(map), None));
    }

    #[cfg(unix)]
    #[test]
    fn unreadable_keymap_backup_is_private() {
        use std::os::unix::fs::PermissionsExt;
        let dir = scratch_dir("keymap-backup-mode");
        let path = dir.join("keymap.json");
        std::fs::write(&path, b"{ not json").unwrap();
        super::write_keymap_file(&path, &super::HostKeymap::default_keymap()).unwrap();
        let others = other_files(&dir);
        let mode = std::fs::metadata(dir.join(&others[0]))
            .unwrap()
            .permissions()
            .mode();
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(
            mode & 0o077,
            0,
            "the backup file has mode {mode:o}, so others can read it"
        );
    }

    #[test]
    fn overwriting_a_readable_keymap_leaves_no_backup() {
        let dir = scratch_dir("keymap-overwrite");
        let path = dir.join("keymap.json");
        super::write_keymap_file(&path, &fixture_keymap()).unwrap();
        super::write_keymap_file(&path, &super::HostKeymap::default_keymap()).unwrap();
        let others = other_files(&dir);
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(others.is_empty(), "{others:?}");
    }
}
