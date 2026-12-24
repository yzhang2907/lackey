//! HaloKey desktop app: tray, settings window, halo overlay. All device logic runs in the
//! `halokey-runtime` thread.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![forbid(unsafe_code)]

mod text;
mod update;

use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use halokey_host::{HostAction, HostKeymap, HostProfile};
use halokey_i18n::tr;
use halokey_proto::{IndicatorLight, Lighting};
use halokey_runtime::{Backends, Command, Config, DeviceInfo, Event, PowerInfo, Service, Snapshot};
use serde::Serialize;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_notification::NotificationExt;

/// Tray icon (sources in `icons/tray*.svg`). The macOS menu bar uses a template image that the
/// system tints for light and dark themes; other platforms use a small image with its own
/// terracotta disc, readable on both dark and light taskbars.
const TRAY_ICON: tauri::image::Image<'static> = if cfg!(target_os = "macos") {
    tauri::include_image!("icons/tray-template.png")
} else {
    tauri::include_image!("icons/tray.png")
};

/// App state: the device service and the config path.
struct App {
    service: Mutex<Option<Service>>,
    config_path: PathBuf,
}

#[derive(Serialize, Clone)]
#[serde(tag = "kind", rename_all = "camelCase")]
enum UiEvent {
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
        halo: halokey_host::Halo,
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

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct UiSnapshot {
    connected: bool,
    online: Option<bool>,
    battery: Option<(Option<u8>, u16, Option<bool>)>,
    heartbeats: u64,
    echoes: u64,
    injected: u64,
    last_error: Option<String>,
    config_path: String,
    paused: bool,
    standby: Option<bool>,
    link: Option<bool>,
    idle_minutes: u64,
    /// MO layers currently held, bottom to top.
    active_layers: Vec<u8>,
    effective_lighting: Option<halokey_host::LayerLighting>,
    /// App version (Cargo.toml), shown in the "About" row of the settings page.
    version: String,
}

impl UiSnapshot {
    fn from(s: Snapshot, config_path: &std::path::Path) -> UiSnapshot {
        UiSnapshot {
            connected: s.connected,
            online: s.online,
            battery: s.battery.map(|b| (b.percent, b.millivolts, b.charging)),
            heartbeats: s.heartbeats,
            echoes: s.echoes,
            injected: s.injected,
            last_error: s.last_error,
            config_path: config_path.display().to_string(),
            paused: s.paused,
            standby: s.standby,
            link: s.link,
            idle_minutes: 0,
            active_layers: s.active_layers,
            effective_lighting: s.effective_lighting,
            version: env!("CARGO_PKG_VERSION").to_string(),
        }
    }
}

fn config_path() -> PathBuf {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("halokey").join("keymap.json")
}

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

/// With `HALOKEY_DEBUG=1`, print every key event and gesture transition to stderr (for
/// troubleshooting).
fn debug_log() -> bool {
    std::env::var_os("HALOKEY_DEBUG").is_some()
}

fn forward(app: &AppHandle, event: Event) {
    let ui = match event {
        Event::Connected => UiEvent::Connected,
        Event::Disconnected => UiEvent::Disconnected,
        Event::Key(e, at) => {
            if debug_log() {
                eprintln!(
                    "[halokey] key event: {} pressed={} at={at:.3}",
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
                eprintln!("[halokey] gesture transitions: {ts:?}");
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
            eprintln!("[halokey] runtime error: {text}");
            UiEvent::Error { text }
        }
        Event::Paused => {
            eprintln!("[halokey] idle, control handed back");
            UiEvent::Paused
        }
        Event::Resumed => {
            eprintln!("[halokey] device activity, taking control again");
            UiEvent::Resumed
        }
        Event::Stopped => UiEvent::Stopped,
        Event::Layers(active) => {
            if debug_log() {
                eprintln!("[halokey] active layers: {active:?}");
            }
            UiEvent::Layers { active }
        }
        Event::KeymapChanged => UiEvent::KeymapChanged,
    };
    let _ = app.emit("halokey", ui);
}

#[tauri::command]
fn snapshot(state: State<'_, App>) -> Result<UiSnapshot, String> {
    let guard = state.service.lock().map_err(|e| e.to_string())?;
    let service = guard.as_ref().ok_or_else(service_not_running)?;
    Ok(UiSnapshot::from(service.snapshot(), &state.config_path))
}

#[tauri::command]
fn get_keymap(state: State<'_, App>) -> Result<serde_json::Value, String> {
    let guard = state.service.lock().map_err(|e| e.to_string())?;
    let service = guard.as_ref().ok_or_else(service_not_running)?;
    let map = service.snapshot().keymap.ok_or_else(|| {
        tr!(
            "还没有键位（等待接收器）",
            "No keymap yet (waiting for the receiver)",
            "まだキーマップがありません（レシーバー待ち）"
        )
    })?;
    let bytes = map.to_json().map_err(|e| e.to_string())?;
    serde_json::from_slice(&bytes).map_err(|e| e.to_string())
}

/// Current list of top-level windows for the APP editor to pick from; when it is unavailable or
/// incomplete, `error` gives the reason instead of failing. The X11 round trips are synchronous, so
/// they run on the blocking thread pool rather than tying up an async runtime worker.
#[tauri::command]
async fn list_windows() -> halokey_wm::WindowList {
    tauri::async_runtime::spawn_blocking(halokey_wm::list_windows)
        .await
        .unwrap_or_else(|e| halokey_wm::WindowList {
            windows: Vec::new(),
            error: Some(e.to_string()),
        })
}

/// Validate only, without saving, so the UI can show errors before saving.
#[tauri::command]
fn validate_keymap(keymap: serde_json::Value) -> Result<(), String> {
    let bytes = serde_json::to_vec(&keymap).map_err(|e| e.to_string())?;
    HostKeymap::from_json(&bytes)
        .map(|_| ())
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn save_keymap(state: State<'_, App>, keymap: serde_json::Value) -> Result<(), String> {
    let bytes = serde_json::to_vec(&keymap).map_err(|e| e.to_string())?;
    let map = HostKeymap::from_json(&bytes).map_err(|e| e.to_string())?;
    for c in &map.controls {
        eprintln!(
            "[halokey] saving keymap: control {} press = {:?}",
            c.index,
            c.effective_press()
        );
    }
    install_keymap(&state, map).map(|_| ())
}

/// Start the device service from the current config file and settings; used at startup and after a
/// failed update install.
fn spawn_service(app: &AppHandle) -> Service {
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

/// Read the keymap file at startup. If it cannot be read, use the device table and return the error
/// for the UI to show.
fn startup_keymap(path: &Path) -> (Option<HostKeymap>, Option<String>) {
    match load_keymap(path) {
        Ok(map) => (map, None),
        Err(e) => {
            eprintln!("could not read the config, using the device table: {e}");
            let path = path.display();
            (
                None,
                Some(tr!(
                    "启动时读不了键位文件 {path}：{e}。现在用的是设备里的键位；原文件没动，在键位页保存时会先把它备份。",
                    "Could not read the keymap file {path} at startup: {e}. HaloKey is using the keys stored on the device; the file is untouched and will be backed up before you save on the Keymap page.",
                    "起動時にキーマップファイル {path} を読み込めませんでした：{e}。いまはデバイスに保存されたキーを使っています。元のファイルはそのままで、キーマップ画面で保存するときに先にバックアップします。"
                )),
            )
        }
    }
}

/// Take out and stop the device thread (releases held keys and hands control back to the device).
/// Waits for the thread to finish.
fn stop_service(app: &AppHandle) {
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
fn quit_app(app: &AppHandle) {
    stop_service(app);
    app.exit(0);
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
            "服务未运行，文件未改动",
            "The device service is not running; the file was not changed",
            "デバイスサービスが動いていないため、ファイルは変更していません"
        )
    })?;
    let normalized = write_keymap_file(&state.config_path, &map)?;
    if !service.send(Command::SetKeymap(map)) {
        return Err(tr!("文件已替换，但设备线程已退出；重启 HaloKey 后生效", "The file was replaced, but the device thread has stopped; restart HaloKey to apply it", "ファイルは置き換えましたが、デバイスのスレッドが停止しています。HaloKey を再起動すると反映されます"));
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
            "{path} 读不了，备份它失败，没有覆盖：{e}",
            "{path} could not be read and backing it up failed, so it was not overwritten: {e}",
            "{path} を読み込めず、バックアップにも失敗したため上書きしていません：{e}"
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
                    "[halokey] unreadable keymap file backed up to {}",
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
async fn import_keymap(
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
            "{path} 太大（{size} 字节），不像键位文件",
            "{path} is too large ({size} bytes) to be a keymap file",
            "{path} は大きすぎます（{size} バイト）。キーマップファイルではなさそうです"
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
async fn export_keymap(app: AppHandle, state: State<'_, App>) -> Result<Option<String>, String> {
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
            "还没有键位文件：先在键位页保存一次",
            "No keymap file yet: save once on the Keymap page first",
            "まだキーマップファイルがありません。先にキーマップ画面で一度保存してください"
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
fn load_default_keymap(state: State<'_, App>) -> Result<serde_json::Value, String> {
    install_keymap(&state, HostKeymap::default_keymap())
}

/// Read the device's six-slot table and replace the current file with a base mapping generated from
/// it.
#[tauri::command]
async fn keymap_from_device(state: State<'_, App>) -> Result<serde_json::Value, String> {
    let replies = ask(&state, Command::ReadKeys, 12)??;
    let bindings: Vec<(u8, Vec<halokey_host::KeyEntry>)> = replies
        .into_iter()
        .map(|r| {
            (
                r.index,
                r.entries
                    .iter()
                    .map(|e| halokey_host::KeyEntry {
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

/// Pick the Vibe Key input source from the output of `pactl list sources short` (name contains
/// AU05, excluding .monitor).
fn pick_vibe_source(list: &str) -> Option<String> {
    list.lines()
        .filter_map(|l| l.split('\t').nth(1))
        .find(|n| n.contains("AU05") && !n.ends_with(".monitor"))
        .map(str::to_string)
}

/// Interpret the result of `pactl list sources short`: say clearly when the sound service cannot be
/// reached, instead of passing it off as "microphone not found".
fn vibe_source_from_pactl(ok: bool, stdout: &str, stderr: &str) -> Result<String, String> {
    if !ok {
        let stderr = stderr.trim();
        return Err(tr!(
            "pactl 失败：{stderr}",
            "pactl failed: {stderr}",
            "pactl が失敗しました：{stderr}"
        ));
    }
    pick_vibe_source(stdout).ok_or_else(|| {
        tr!(
            "没有找到 Vibe Key 的麦克风（本体开着、收音打开了吗？）",
            "Vibe Key microphone not found (is the key unit on and capture enabled?)",
            "Vibe Key のマイクが見つかりません（本体の電源と集音はオンになっていますか？）"
        )
    })
}

/// Linux: make the Vibe Key the system default input (both PipeWire and PulseAudio accept pactl).
#[tauri::command]
async fn set_default_audio_input() -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(|| {
        let out = std::process::Command::new("pactl")
            .args(["list", "sources", "short"])
            .output()
            .map_err(|e| {
                tr!(
                    "找不到 pactl：{e}",
                    "pactl not found: {e}",
                    "pactl が見つかりません：{e}"
                )
            })?;
        let name = vibe_source_from_pactl(
            out.status.success(),
            &String::from_utf8_lossy(&out.stdout),
            &String::from_utf8_lossy(&out.stderr),
        )?;
        let out = std::process::Command::new("pactl")
            .args(["set-default-source", &name])
            .output()
            .map_err(|e| e.to_string())?;
        if !out.status.success() {
            let stderr = String::from_utf8_lossy(&out.stderr);
            let stderr = stderr.trim();
            return Err(tr!(
                "pactl set-default-source 失败：{stderr}",
                "pactl set-default-source failed: {stderr}",
                "pactl set-default-source が失敗しました：{stderr}"
            ));
        }
        Ok(name)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// The device's six-slot table: `(index, [(type, code)])`.
type DeviceKeys = Vec<(u8, Vec<(u8, u8)>)>;

#[tauri::command]
async fn read_device_keys(state: State<'_, App>) -> Result<DeviceKeys, String> {
    let replies = ask(&state, Command::ReadKeys, 12)??;
    Ok(replies
        .into_iter()
        .map(|r| {
            (
                r.index,
                r.entries.iter().map(|e| (e.kind.byte(), e.code)).collect(),
            )
        })
        .collect())
}

#[derive(Serialize, serde::Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
struct UiLight {
    kind: u8,
    work_time: u8,
    breathe_level: u8,
    breathe_brightness: u8,
    always_on_brightness: u8,
}

#[derive(Serialize, serde::Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
struct UiLighting {
    mode: u8,
    brightness: u8,
    lights: Vec<UiLight>,
}

impl From<Lighting> for UiLighting {
    fn from(l: Lighting) -> UiLighting {
        UiLighting {
            mode: l.mode,
            brightness: l.brightness,
            lights: l
                .lights
                .iter()
                .map(|x| UiLight {
                    kind: x.kind,
                    work_time: x.work_time,
                    breathe_level: x.breathe_level,
                    breathe_brightness: x.breathe_brightness,
                    always_on_brightness: x.always_on_brightness,
                })
                .collect(),
        }
    }
}

impl TryFrom<UiLighting> for Lighting {
    type Error = String;
    fn try_from(u: UiLighting) -> Result<Lighting, String> {
        if u.lights.len() != 4 {
            return Err(tr!(
                "指示灯参数必须有四盏灯",
                "Light settings must cover four lights",
                "ライトの設定には 4 つのライトが必要です"
            ));
        }
        let light = |x: &UiLight| IndicatorLight {
            kind: x.kind,
            work_time: x.work_time,
            breathe_level: x.breathe_level,
            breathe_brightness: x.breathe_brightness,
            always_on_brightness: x.always_on_brightness,
        };
        Ok(Lighting {
            mode: u.mode,
            brightness: u.brightness,
            lights: [
                light(&u.lights[0]),
                light(&u.lights[1]),
                light(&u.lights[2]),
                light(&u.lights[3]),
            ],
        })
    }
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct UiDeviceInfo {
    firmware: Option<String>,
    dongle_firmware: Option<String>,
    noise_reduction: Option<[u8; 4]>,
    lighting: Option<UiLighting>,
    errors: Vec<String>,
}

impl From<DeviceInfo> for UiDeviceInfo {
    fn from(i: DeviceInfo) -> UiDeviceInfo {
        UiDeviceInfo {
            firmware: i.firmware,
            dongle_firmware: i.dongle_firmware,
            noise_reduction: i.noise_reduction,
            lighting: i.lighting.map(UiLighting::from),
            errors: i.errors,
        }
    }
}

#[tauri::command]
async fn device_info(state: State<'_, App>) -> Result<UiDeviceInfo, String> {
    ask(&state, Command::QueryInfo, 12).map(UiDeviceInfo::from)
}

#[tauri::command]
async fn set_lighting(state: State<'_, App>, lighting: UiLighting) -> Result<UiLighting, String> {
    let desired = Lighting::try_from(lighting)?;
    let result = ask(&state, |tx| Command::SetLighting(desired, tx), 20)??;
    Ok(result.into())
}

#[derive(Serialize, serde::Deserialize, Clone, Copy, PartialEq, Debug)]
#[serde(rename_all = "lowercase")]
enum HaloPosition {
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
struct HaloSettings {
    position: HaloPosition,
    timeout_seconds: u64,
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
    fn size_px(&self) -> u32 {
        match self.size {
            HaloSize::Small => 280,
            HaloSize::Medium => 360,
            HaloSize::Large => 440,
        }
    }
}

/// The wheel window has a hint line below the ring.
const HALO_HINT_HEIGHT: u32 = 28;

/// Top-left corner of the wheel window in physical coordinates: the pointer (physical pixels) minus
/// half of the window's logical size × scale, never past the top-left corner of the screen.
fn halo_window_origin(cursor_x: f64, cursor_y: f64, size: u32, scale: f64) -> (f64, f64) {
    let half = f64::from(size) * scale / 2.0;
    ((cursor_x - half).max(0.0), (cursor_y - half).max(0.0))
}

#[derive(Serialize, serde::Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase", default)]
struct AppSettings {
    idle_minutes: u64,
    halo: HaloSettings,
    /// When the settings window closes, stay in the tray (true) or quit (false).
    close_to_tray: bool,
    /// UI language: `en` / `zh` / `ja`. Stored as a string; unknown values are treated as English
    /// and do not invalidate the other settings.
    lang: String,
    updates: UpdateSettings,
}

/// Settings for automatic updates.
#[derive(Serialize, serde::Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase", default)]
struct UpdateSettings {
    /// Whether to check for updates automatically.
    auto_check: bool,
    /// The version already notified about, to avoid repeated interruptions.
    notified_version: Option<String>,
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
) -> Result<AppSettings, String> {
    if !current.is_object() {
        current = serde_json::json!({});
    }
    deep_merge(&mut current, patch);
    let settings: AppSettings = serde_json::from_value(current).map_err(|e| {
        tr!(
            "设置格式无效：{e}",
            "Invalid settings format: {e}",
            "設定の形式が不正です：{e}"
        )
    })?;
    if !(1..=60).contains(&settings.halo.timeout_seconds) {
        return Err(tr!(
            "转盘自动关闭时间应为 1–60 秒",
            "Halo wheel auto-close must be 1–60 s",
            "ハローの自動クローズは 1–60 秒にしてください"
        ));
    }
    if settings.idle_minutes > 1440 {
        return Err(tr!(
            "空闲时间最多 1440 分钟",
            "Idle time can be at most 1440 minutes",
            "アイドル時間は最大 1440 分です"
        ));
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

fn load_settings(config_path: &std::path::Path) -> AppSettings {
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
fn patch_settings(
    config_path: &std::path::Path,
    patch: &serde_json::Value,
) -> Result<AppSettings, String> {
    // The lock only holds a (), so keep using it even when poisoned
    let _io = SETTINGS_IO.lock().unwrap_or_else(PoisonError::into_inner);
    let settings = merge_settings(load_settings_value(config_path), patch)?;
    save_settings(config_path, &settings)?;
    Ok(settings)
}

/// Write the settings back to the file, merging them into the raw JSON first so unknown keys are
/// not lost. The caller must hold `SETTINGS_IO` (see `patch_settings`).
fn save_settings(config_path: &std::path::Path, settings: &AppSettings) -> Result<(), String> {
    let path = settings_path(config_path);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let mut raw = load_settings_value(config_path);
    deep_merge(
        &mut raw,
        &serde_json::to_value(settings).map_err(|e| e.to_string())?,
    );
    // Write a temporary file in the same directory, then rename it into place: readers that take no
    // lock only ever see the old file or the new one, never a half-written one. Writes are already
    // serialized by `SETTINGS_IO`, so a fixed temporary file name is enough.
    let tmp = path.with_extension("json.tmp");
    let bytes = serde_json::to_vec_pretty(&raw).map_err(|e| e.to_string())?;
    std::fs::write(&tmp, bytes)
        .and_then(|()| std::fs::rename(&tmp, &path))
        .map_err(|e| {
            let _ = std::fs::remove_file(&tmp);
            e.to_string()
        })
}

/// Build the tray menu in the UI language; when `update` is a new version number, add an "Install
/// update" item.
fn build_tray_menu(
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
fn refresh_tray_menu(app: &AppHandle, update: Option<&str>) {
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

#[tauri::command]
fn get_settings(state: State<'_, App>) -> AppSettings {
    load_settings(&state.config_path)
}

/// Merge a piece of settings (overwriting only the given keys), write the file and apply it
/// immediately. When the device service is absent (for example while an update is being installed),
/// only save: the service picks it up from the file on its next start. This does not count as a
/// failure, so the settings page does not flip back a value that was saved.
#[tauri::command]
fn set_settings(
    app: AppHandle,
    state: State<'_, App>,
    patch: serde_json::Value,
) -> Result<AppSettings, String> {
    // A validation failure is reported directly and leaves the file alone; the lock is released at
    // the end of this step and is not held while the tray is rebuilt below
    let settings = patch_settings(&state.config_path, &patch)?;
    // The language changed: switch the backend messages at once and rebuild the tray menu, keeping
    // the "Install update" item when an update can be installed.
    if patch.get("lang").is_some() {
        halokey_i18n::set(text::resolve_lang(&settings.lang));
        let available = app.state::<update::Updates>().available_version();
        refresh_tray_menu(&app, available.as_deref());
    }
    let guard = state.service.lock().map_err(|e| e.to_string())?;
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
        return Err(device_thread_stopped());
    }
    Ok(settings)
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct UiPower {
    standby: Option<bool>,
    standby_delay: Option<u32>,
    sleep_delay: Option<u32>,
    mic_enabled: Option<bool>,
    noise_reduction: Option<u8>,
    errors: Vec<String>,
}

impl From<PowerInfo> for UiPower {
    fn from(p: PowerInfo) -> UiPower {
        UiPower {
            standby: p.standby,
            standby_delay: p.standby_delay,
            sleep_delay: p.sleep_delay,
            mic_enabled: p.mic_enabled,
            noise_reduction: p.noise_reduction.map(|n| n.level),
            errors: p.errors,
        }
    }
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
fn ask<T: Send + 'static>(
    state: &State<'_, App>,
    make: impl FnOnce(std::sync::mpsc::Sender<T>) -> Command,
    secs: u64,
) -> Result<T, String> {
    let (tx, rx) = std::sync::mpsc::channel();
    send_command(state, make(tx))?;
    rx.recv_timeout(std::time::Duration::from_secs(secs))
        .map_err(|_| {
            tr!(
                "设备没有在限定时间内回复",
                "The device did not reply in time",
                "デバイスが時間内に応答しませんでした"
            )
        })
}

#[tauri::command]
async fn power_info(state: State<'_, App>) -> Result<UiPower, String> {
    ask(&state, Command::QueryPower, 15).map(UiPower::from)
}

#[tauri::command]
async fn set_sleep_delay(state: State<'_, App>, seconds: u32) -> Result<u32, String> {
    ask(&state, |tx| Command::SetSleepDelay(seconds, tx), 15)?
}

#[tauri::command]
async fn set_standby_delay(state: State<'_, App>, seconds: u32) -> Result<u32, String> {
    ask(&state, |tx| Command::SetStandbyDelay(seconds, tx), 15)?
}

#[tauri::command]
async fn set_noise_reduction(state: State<'_, App>, level: u8) -> Result<u8, String> {
    ask(&state, |tx| Command::SetNoiseReduction(level, tx), 15)?.map(|n| n.level)
}

/// Location of the launch-at-login entry: XDG autostart on Linux, a per-user LaunchAgent on macOS.
/// On macOS, a missing HOME is an error rather than falling back to the current directory (which
/// would write the plist to `./Library/LaunchAgents`).
fn autostart_path() -> Result<PathBuf, String> {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    if cfg!(target_os = "macos") {
        let home = home.ok_or_else(|| {
            tr!(
                "没有 HOME 环境变量，找不到 ~/Library/LaunchAgents",
                "HOME is not set, so ~/Library/LaunchAgents cannot be found",
                "HOME 環境変数がないため ~/Library/LaunchAgents が見つかりません"
            )
        })?;
        return Ok(home
            .join("Library/LaunchAgents")
            .join(format!("{LAUNCH_AGENT_LABEL}.plist")));
    }
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| home.map(|h| h.join(".config")))
        .unwrap_or_else(|| PathBuf::from("."));
    Ok(base.join("autostart").join("halokey.desktop"))
}

/// Label of the LaunchAgent, identical to the bundle identifier.
const LAUNCH_AGENT_LABEL: &str = "dev.halokey.app";

/// XDG autostart entry with Exec pointing to `exe`.
fn desktop_entry(exe: &Path) -> String {
    format!(
        "[Desktop Entry]\nType=Application\nName=halokey\nComment=Ulanzi Vibe Key control center\nExec={}\nIcon=halokey-app\nTerminal=false\nX-GNOME-Autostart-enabled=true\n",
        exe.display()
    )
}

/// macOS LaunchAgent: start `exe` once at login; KeepAlive is not set, so it is not relaunched
/// after the user quits.
fn launch_agent_plist(exe: &Path) -> String {
    let exe = exe
        .display()
        .to_string()
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
<plist version=\"1.0\">\n\
<dict>\n\
\t<key>Label</key>\n\
\t<string>{LAUNCH_AGENT_LABEL}</string>\n\
\t<key>ProgramArguments</key>\n\
\t<array>\n\
\t\t<string>{exe}</string>\n\
\t</array>\n\
\t<key>RunAtLoad</key>\n\
\t<true/>\n\
\t<key>ProcessType</key>\n\
\t<string>Interactive</string>\n\
</dict>\n\
</plist>\n"
    )
}

/// macOS applies App Translocation to downloaded apps that have not been moved: they run from a
/// random read-only path, which changes on the next launch.
fn is_translocated(exe: &Path) -> bool {
    exe.components()
        .any(|c| c.as_os_str() == std::ffi::OsStr::new("AppTranslocation"))
}

#[tauri::command]
fn get_autostart() -> bool {
    autostart_path().is_ok_and(|p| p.exists())
}

/// Launch at login: write / delete the login entry (XDG autostart on Linux, LaunchAgent on macOS),
/// pointing to the current executable.
#[tauri::command]
fn set_autostart(enabled: bool) -> Result<bool, String> {
    let path = autostart_path()?;
    if !enabled {
        match std::fs::remove_file(&path) {
            Ok(()) => return Ok(false),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(false),
            Err(e) => return Err(e.to_string()),
        }
    }
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let entry = if cfg!(target_os = "macos") {
        if is_translocated(&exe) {
            return Err(tr!("HaloKey 正从临时位置运行（App Translocation），这个路径下次登录就失效了。请先把 HaloKey 拖进「应用程序」文件夹，再打开它开启登录启动", "HaloKey is running from a temporary location (App Translocation), which will not exist at next login. Drag HaloKey into the Applications folder, open it from there, then turn on Launch at login", "HaloKey が一時的な場所から実行されています（App Translocation）。この場所は次回ログイン時には使えません。HaloKey を「アプリケーション」フォルダにドラッグし、そこから開いてからログイン時の起動をオンにしてください"));
        }
        launch_agent_plist(&exe)
    } else {
        desktop_entry(&exe)
    };
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    std::fs::write(&path, entry).map_err(|e| e.to_string())?;
    Ok(true)
}

/// Write the base layer's press entries of the six controls into the device's own table, so the
/// device emits them directly when the app is not running. Only pure keyboard / mouse page entries
/// are written; controls with other actions (apps, macros, halos, pointer) keep the device's
/// current value.
#[tauri::command]
async fn write_device_keys(state: State<'_, App>) -> Result<Vec<String>, String> {
    let map = {
        let guard = state.service.lock().map_err(|e| e.to_string())?;
        let service = guard.as_ref().ok_or_else(service_not_running)?;
        service
            .snapshot()
            .keymap
            .ok_or_else(|| tr!("还没有键位", "No keymap yet", "まだキーマップがありません"))?
    };
    let mut report = Vec::new();
    for control in &map.controls {
        let Some(HostAction::Keyboard(entries)) = Some(control.effective_press()) else {
            let index = control.index;
            report.push(tr!(
                "控件 {index}：非键盘动作，设备表保持不变",
                "Control {index}: not a keyboard action; the device table was left unchanged",
                "コントロール {index}：キーボード動作ではないため、デバイスの表は変更していません"
            ));
            continue;
        };
        let entries: Vec<halokey_proto::KeyEntry> = entries
            .iter()
            .filter(|e| e.code != 0 || e.kind != 2)
            .map(|e| halokey_proto::KeyEntry::from_bytes(e.kind, e.code))
            .collect();
        let entries = if entries.is_empty() {
            vec![halokey_proto::KeyEntry::keyboard(0x01)]
        } else {
            entries
        };
        if entries.len() > halokey_proto::keyconfig::MAX_ENTRIES {
            let index = control.index;
            let max = halokey_proto::keyconfig::MAX_ENTRIES;
            report.push(tr!(
                "控件 {index}：条目超过 {max} 个，跳过",
                "Control {index}: more than {max} entries, skipped",
                "コントロール {index}：エントリが {max} 個を超えるためスキップしました"
            ));
            continue;
        }
        match ask(
            &state,
            |tx| Command::WriteKey(control.index, entries, tx),
            12,
        )? {
            Ok(reply) => {
                let (index, count) = (reply.index, reply.entries.len());
                report.push(tr!(
                    "控件 {index}：已写入 {count} 个条目并读回核对",
                    "Control {index}: wrote {count} entries and verified them by reading back",
                    "コントロール {index}：{count} 個のエントリを書き込み、読み戻して確認しました"
                ))
            }
            Err(e) => {
                let index = control.index;
                report.push(tr!(
                    "控件 {index}：失败 {e}",
                    "Control {index}: failed: {e}",
                    "コントロール {index}：失敗しました：{e}"
                ))
            }
        }
    }
    Ok(report)
}

fn show_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.set_focus();
    }
}

/// Open the settings window at the "Updates" section: both the tray's "Install update" and clicking
/// the update notification go through here.
fn show_updates(app: &AppHandle) {
    show_main(app);
    if let Err(e) = app.emit("halokey", UiEvent::ShowUpdates) {
        eprintln!("[halokey] could not send showUpdates: {e}");
    }
}

fn main() {
    // WebKitGTK's DMA-BUF renderer shows a blank window on NVIDIA; turn it off unless it was set
    // explicitly.
    #[cfg(target_os = "linux")]
    if std::env::var_os("WEBKIT_DISABLE_DMABUF_RENDERER").is_none() {
        std::env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1");
    }
    tauri::Builder::default()
        .manage(App {
            service: Mutex::new(None),
            config_path: config_path(),
        })
        .manage(update::Updates::default())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            snapshot,
            get_keymap,
            validate_keymap,
            list_windows,
            save_keymap,
            read_device_keys,
            device_info,
            set_lighting,
            get_autostart,
            set_autostart,
            write_device_keys,
            get_settings,
            set_settings,
            import_keymap,
            export_keymap,
            load_default_keymap,
            keymap_from_device,
            set_default_audio_input,
            power_info,
            set_sleep_delay,
            set_standby_delay,
            set_noise_reduction,
            update::update_status,
            update::check_update,
            update::install_update,
            update::open_release_notes
        ])
        .setup(|app| {
            // macOS: show only the menu bar icon, without a Dock or Cmd-Tab entry.
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);
            // For debugging: HALOKEY_SHOW_MAIN=1 shows the settings window at startup, saving a
            // click on the tray.
            if std::env::var_os("HALOKEY_SHOW_MAIN").is_some() {
                show_main(app.handle());
            }
            // Backend messages (errors, status) follow the UI language; set it before starting the
            // device service, so that errors reported right at startup are in the right language
            // too
            let lang = text::resolve_lang(&load_settings(&app.state::<App>().config_path).lang);
            halokey_i18n::set(lang);
            let service = spawn_service(app.handle());
            *app.state::<App>().service.lock().expect("state lock") = Some(service);

            let menu = build_tray_menu(app.handle(), lang, None)?;
            TrayIconBuilder::with_id("tray")
                .icon(TRAY_ICON)
                .icon_as_template(cfg!(target_os = "macos"))
                .tooltip("HaloKey")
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
                eprintln!("[halokey] could not register the notification click callback: {e}");
            }
            // Start the background checks only after the tray is built, so there is a tray to
            // update when a new version is found.
            update::spawn_loop(app.handle().clone());
            Ok(())
        })
        .on_window_event(|window, event| {
            // Closing the settings window: stay in the tray (just hide) or quit, depending on the
            // setting.
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                if window.label() == "main" {
                    let close_to_tray =
                        load_settings(&window.state::<App>().config_path).close_to_tray;
                    if close_to_tray {
                        api.prevent_close();
                        let _ = window.hide();
                    } else {
                        quit_app(window.app_handle());
                    }
                }
            }
        })
        .run(tauri::generate_context!())
        .expect("HaloKey failed to start");
}

/// Common error for commands when the device service is not up (or is restarting).
fn service_not_running() -> String {
    tr!(
        "服务未运行",
        "The device service is not running",
        "デバイスサービスが動いていません"
    )
}

/// Common error when the device thread has exited and commands cannot be sent.
fn device_thread_stopped() -> String {
    tr!(
        "设备线程已退出",
        "The device thread has stopped",
        "デバイスのスレッドが停止しています"
    )
}

#[cfg(test)]
mod tests {
    #[test]
    fn launch_agent_runs_the_exe_once_at_login() {
        let plist = super::launch_agent_plist(std::path::Path::new(
            "/Applications/halokey.app/Contents/MacOS/halokey-app",
        ));
        assert!(plist.contains("<string>dev.halokey.app</string>"));
        assert!(
            plist.contains("<string>/Applications/halokey.app/Contents/MacOS/halokey-app</string>")
        );
        assert!(plist.contains("<key>RunAtLoad</key>\n\t<true/>"));
        assert!(!plist.contains("KeepAlive"));
    }

    #[test]
    fn launch_agent_escapes_xml_in_the_path() {
        let plist =
            super::launch_agent_plist(std::path::Path::new("/Users/a&b/<x>.app/halokey-app"));
        assert!(plist.contains("<string>/Users/a&amp;b/&lt;x&gt;.app/halokey-app</string>"));
    }

    #[test]
    fn translocated_paths_are_detected() {
        assert!(super::is_translocated(std::path::Path::new(
            "/private/var/folders/xy/abc/T/AppTranslocation/1234-ABCD/d/halokey.app/Contents/MacOS/halokey-app"
        )));
        assert!(!super::is_translocated(std::path::Path::new(
            "/Applications/halokey.app/Contents/MacOS/halokey-app"
        )));
    }

    #[test]
    fn desktop_entry_points_at_the_exe() {
        let entry = super::desktop_entry(std::path::Path::new("/usr/bin/halokey-app"));
        assert!(entry.starts_with("[Desktop Entry]\n"));
        assert!(entry.contains("\nExec=/usr/bin/halokey-app\n"));
    }

    #[test]
    fn picks_the_vibe_key_capture_source_and_skips_monitors() {
        let list = "94\talsa_output.platform-hdmi.monitor\tPipeWire\ts32le 2ch 48000Hz\tRUNNING\n\
                    4779424\talsa_input.usb-AU05_AU05_202609xxxxxx-00.analog-stereo\tPipeWire\ts24le 2ch 48000Hz\tSUSPENDED\n\
                    4779425\talsa_input.usb-AU05_AU05_202609xxxxxx-00.analog-stereo.monitor\tPipeWire\ts24le 2ch 48000Hz\tSUSPENDED\n";
        assert_eq!(
            pick_vibe_source(list).as_deref(),
            Some("alsa_input.usb-AU05_AU05_202609xxxxxx-00.analog-stereo")
        );
        assert_eq!(
            pick_vibe_source("1\talsa_input.usb-Other-00.analog-stereo\tPipeWire\n"),
            None
        );
        assert_eq!(pick_vibe_source(""), None);
    }

    #[test]
    fn pactl_failures_report_the_real_reason() {
        // No language is set in tests, so backend messages are in the default English
        assert_eq!(
            vibe_source_from_pactl(false, "", "Connection failure: Connection refused\n"),
            Err("pactl failed: Connection failure: Connection refused".to_string())
        );
        assert_eq!(
            vibe_source_from_pactl(
                true,
                "1\talsa_input.usb-Other-00.analog-stereo\tPipeWire\n",
                ""
            ),
            Err(
                "Vibe Key microphone not found (is the key unit on and capture enabled?)"
                    .to_string()
            )
        );
        assert_eq!(
            vibe_source_from_pactl(
                true,
                "2\talsa_input.usb-AU05_AU05_202609xxxxxx-00.analog-stereo\tPipeWire\n",
                ""
            ),
            Ok("alsa_input.usb-AU05_AU05_202609xxxxxx-00.analog-stereo".to_string())
        );
    }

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
        assert!(merge_settings(
            serde_json::json!({}),
            &serde_json::json!({ "halo": { "timeoutSeconds": 0 } })
        )
        .is_err());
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
        assert!(matches!(text::resolve_lang(&merged.lang), text::Lang::En));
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
            "halokey-settings-atomic-{}-{}",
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
            "halokey-settings-{}-{}",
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

    fn tauri_conf() -> serde_json::Value {
        serde_json::from_str(include_str!("../tauri.conf.json")).unwrap()
    }

    #[test]
    fn config_does_not_create_a_second_tray_icon() {
        // A trayIcon in the config would make Tauri create another tray icon without a menu; the
        // tray is only created in setup.
        assert!(tauri_conf()["app"].get("trayIcon").is_none());
    }

    #[test]
    fn linux_window_icon_is_not_upscaled_from_32px() {
        // On Linux the default window icon is the first PNG in bundle.icon, which the Dock and
        // Alt+Tab display enlarged.
        let conf = tauri_conf();
        let first_png = conf["bundle"]["icon"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|v| v.as_str())
            .find(|p| p.ends_with(".png"))
            .unwrap();
        let png = std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(first_png))
            .unwrap();
        // The PNG IHDR directly follows the 8-byte signature: length 4 + type 4, with the width in
        // bytes 16..20 (big-endian).
        let width = u32::from_be_bytes(png[16..20].try_into().unwrap());
        assert!(width >= 128, "{first_png} is only {width}px");
    }

    #[test]
    fn updater_is_configured_for_github_releases() {
        let conf = tauri_conf();
        assert_eq!(conf["bundle"]["createUpdaterArtifacts"], true);
        let up = &conf["plugins"]["updater"];
        assert_eq!(
            up["endpoints"],
            serde_json::json!([
                "https://github.com/jiangzhuo/halokey/releases/latest/download/latest.json"
            ])
        );
        assert_eq!(up["windows"]["installMode"], "passive");
        assert!(up["pubkey"].as_str().is_some_and(|k| k.len() > 40));
    }

    /// A fresh temporary directory for each test.
    fn scratch_dir(tag: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "halokey-{tag}-{}-{}",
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
        use halokey_host::{KeyEntry, MacroStep, NamedHostAction};
        let step = MacroStep::Keyboard((4..28).map(KeyEntry::new).collect());
        let mut map = super::HostKeymap::default_keymap();
        for slot in 0..2u8 {
            map.action_library.push(NamedHostAction {
                id: format!("00000000-0000-4000-8000-{slot:012}"),
                name: format!("Macro {slot}"),
                slot,
                action: super::HostAction::Macro(vec![step.clone(); 32]),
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
