# Settings writes, keymap import/export, documentation screenshots and .deb · Phase 6 implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Make every item on the settings page writable (lighting mode / brightness, sleep, standby, capture, noise reduction, system default input, window close behavior, reading and writing the device key table), and let the keymap file be imported / exported / loaded from the default / generated from the device; put screenshots of the new interface in the README; build the version 0.1.0 .deb and install it on this machine.

**Architecture:** The Rust side already has `set_lighting / set_sleep_delay / set_standby_delay / set_mic_enabled / set_noise_reduction / read_device_keys / write_device_keys`; only five new commands (`import_keymap / export_keymap / load_default_keymap / keymap_from_device / set_default_audio_input`) and one setting `closeToTray` are added. File dialogs use the Rust API of `tauri-plugin-dialog` (blocking, run in `spawn_blocking`), with no new package on the frontend. The frontend only extends the `api` bridge and `Settings.svelte`; through props the settings page learns whether the draft has unsaved changes and whether the keymap has backlight records, which decides whether the three "replace the keymap file" actions are available and whether the lighting mode is read-only.

**Tech Stack:** Rust (`apps/halokey`, Tauri 2.12 + `tauri-plugin-dialog 2`), Svelte 5 + vitest (`ui/`), Playwright (screenshots), `cargo tauri build --bundles deb`.

**Spec:** `docs/superpowers/specs/2026-10-17-settings-ui-redesign-design.md` §6 (the seven cards of the settings page), §7 (to be decided in phase 5: coexistence of the lighting mode and the per-layer backlight), §8 (`set_default_audio_input / import_keymap / export_keymap`), §9 (device write failures show red text in the row, no popup), §11, §12 phases 5–6.

## Global Constraints

- On the settings page, "every change is written to the device immediately and verified by reading back; failures show red text on the right of the row; there is no save button" (§6); "device write failure: red text in the row + event log; no popup" (§9).
- Lighting: `set_lighting` needs the complete records of the four lights (`Lighting::try_from` rejects anything other than 4 items), so a global change passes `device_info().lighting` back as is and changes only `mode / brightness`; the runtime invalidates its own cache after `SetLighting` and rewrites at the next layer switch. When the keymap file has any backlight record (`lighting` or any `layers[].lighting`), the lighting mode and all-on brightness are shown read-only with the hint "Owned by layer backlight" (the conclusion of the open item in §7).
- Capture switch: the hardware acknowledges `set_mic_enabled(true)` but still reads back false (measured 2026-10-18); the interface must show the read-back value, and show "Device did not accept it" in red when they differ.
- Replacing the keymap file (import / load default / generate from device) both writes the file and sends it to the runtime; while the keymap page has unsaved changes, these three buttons are disabled with a hint, so that no changes are lost.
- The device serial number does not appear in any document, test sample or log example (AGENTS.md): the serial number in `pactl` source names is written as `202609xxxxxx`.
- All new strings go through `t()`, and the EN / JA tables have the same key set (enforced by a test); no Chinese literals are left in `.svelte` templates.
- At the end of every task: `cd ui && npm test && npm run check && npm run build`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` and `python3 tools/check_docs.py` are all green; commits are in English, ending with `Co-Authored-By: Claude Fable 5.1 <noreply@anthropic.com>`.
- `cargo` is in `~/.cargo/bin`; the release build `cargo build --release -p halokey-app` embeds `ui/dist`, so run `npm run build` first.

## Review Focus

1. **Importing an old-version / broken keymap.json** (version 5, missing controls, invalid UUID): it must be rejected by Rust validation, the original file must not change, and the error is shown in the "Keymap file" card. → Task 1 `import_keymap` calls `HostKeymap::from_json` before writing the file; a Task 4 test checks that when the mock returns an error the card shows red text and `onKeymapReplaced` is not called.
2. **The capture switch reads back differently after a write**: the interface must not give the false impression of "On". → A Task 3 test mocks `setMicEnabled` to return `false` and asserts that the switch goes back to off and "Device did not accept it" appears.
3. **Changing the lighting mode when the keymap file has backlight records**: the next layer switch would have the runtime overwrite it, and the user would think it is broken. → In Task 3, with `hasBacklight = true` the lighting rows are read-only + a hint, and the test asserts that there are no clickable mode buttons.
4. **No Vibe Key microphone (device off, pactl missing, Wayland with PipeWire but without pactl)**: "Set as default input" must give the reason rather than be silent. → Task 1 test that `pick_vibe_source` returns `None` + the command's error text; Task 3 test that a mock rejection shows red text in the row.
5. **The user clicks cancel in the dialog when exporting**: no error, and no empty file written. → In Task 1 a cancelled `export_keymap` returns `Ok(None)`; a Task 4 test checks that no message is shown when the mock returns `null`.

---

## File structure

```
apps/halokey/Cargo.toml              + tauri-plugin-dialog = "2"
apps/halokey/src/main.rs             AppSettings.close_to_tray; UiSnapshot.version; install_keymap();
                                     import_keymap / export_keymap / load_default_keymap / keymap_from_device /
                                     set_default_audio_input; pick_vibe_source(); on_window_event reads closeToTray; delete set_idle_minutes
apps/halokey/tauri.conf.json         version 0.1.0
Cargo.toml                           workspace version 0.1.0
ui/src/lib/tauri.ts                  12 new api functions + mocks; AppSettings.closeToTray; UiSnapshot.version
ui/src/lib/__tests__/tauri.test.ts   mock behavior
ui/src/pages/Settings.svelte         all seven cards writable; props dirty / hasBacklight / onKeymapReplaced
ui/src/pages/__tests__/settings.test.svelte.ts
ui/src/App.svelte                    pass dirty / hasBacklight / onKeymapReplaced
ui/src/lib/i18n.ts                   new strings (EN / JA)
docs/03-config-format.md (+zh)       new "settings.json" section
docs/screenshots/keymap-en.png, keymap-zh.png, settings-en.png
README.md / README.zh.md             screenshots + one sentence on the settings page features
```

---

### Task 1: Rust — keymap file commands, system default input, window close behavior, version number

**Files:**
- Modify: `apps/halokey/Cargo.toml`, `apps/halokey/src/main.rs`
- Test: `#[cfg(test)] mod tests` of `apps/halokey/src/main.rs` (exists, append)

**Interfaces (Produces):**
- `AppSettings { idle_minutes, halo, close_to_tray: bool /* default true */ }` (serde camelCase → `closeToTray`)
- `UiSnapshot.version: String` (`env!("CARGO_PKG_VERSION")`)
- Commands:
  - `import_keymap(app, state) -> Result<Option<serde_json::Value>, String>`: opens a file dialog (JSON filter), cancel → `Ok(None)`; otherwise validate with `HostKeymap::from_json` → `install_keymap` → return the normalized JSON.
  - `export_keymap(app, state) -> Result<Option<String>, String>`: save dialog (default name `keymap.json`), cancel → `Ok(None)`; otherwise copy the config file as is to the target path and return the path.
  - `load_default_keymap(state) -> Result<serde_json::Value, String>`: `HostKeymap::default_keymap()` → `install_keymap`.
  - `keymap_from_device(state) -> Result<serde_json::Value, String>`: `Command::ReadKeys` → `HostKeymap::from_device_bindings` → `install_keymap`.
  - `set_default_audio_input() -> Result<String, String>`: from `pactl list sources short`, pick the source that contains `AU05` and is not a `.monitor`, run `pactl set-default-source`, and return the source name.
- Pure functions: `fn pick_vibe_source(list: &str) -> Option<String>`; `fn install_keymap(state: &App, map: HostKeymap) -> Result<serde_json::Value, String>` (writes the normalized JSON to `config_path` + `SetKeymap`; `save_keymap` now calls it).
- Delete: `set_idle_minutes` (the frontend uses `set_settings` instead).

- [ ] **Step 1: Write the failing tests (append to the tests module of main.rs)**

```rust
    #[test]
    fn picks_the_vibe_key_capture_source_and_skips_monitors() {
        let list = "94\talsa_output.platform-hdmi.monitor\tPipeWire\ts32le 2ch 48000Hz\tRUNNING\n\
                    4779424\talsa_input.usb-AU05_AU05_202609xxxxxx-00.analog-stereo\tPipeWire\ts24le 2ch 48000Hz\tSUSPENDED\n\
                    4779425\talsa_input.usb-AU05_AU05_202609xxxxxx-00.analog-stereo.monitor\tPipeWire\ts24le 2ch 48000Hz\tSUSPENDED\n";
        assert_eq!(
            pick_vibe_source(list).as_deref(),
            Some("alsa_input.usb-AU05_AU05_202609xxxxxx-00.analog-stereo")
        );
        assert_eq!(pick_vibe_source("1\talsa_input.usb-Other-00.analog-stereo\tPipeWire\n"), None);
        assert_eq!(pick_vibe_source(""), None);
    }

    #[test]
    fn settings_default_close_to_tray_and_merge_keeps_it() {
        let s = AppSettings::default();
        assert!(s.close_to_tray);
        let merged: AppSettings = serde_json::from_value(serde_json::json!({ "idleMinutes": 3 })).unwrap();
        assert!(merged.close_to_tray, "missing fields use defaults");
        let off: AppSettings = serde_json::from_value(serde_json::json!({ "closeToTray": false })).unwrap();
        assert!(!off.close_to_tray);
    }
```

- [ ] **Step 2: Run and confirm they fail** — `cargo test -p halokey-app 2>&1 | grep -E "^error|cannot find"` → `pick_vibe_source` is undefined, `close_to_tray` does not exist.

- [ ] **Step 3: Implement**

Add `tauri-plugin-dialog = "2"` to `[dependencies]` in `apps/halokey/Cargo.toml`.

`main.rs`:

```rust
// Add the field to AppSettings (keeping the #[serde(default)] behavior: default on the struct is enough; otherwise give the field #[serde(default = "default_true")])
#[derive(Serialize, serde::Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase", default)]
struct AppSettings {
    idle_minutes: u64,
    halo: HaloSettings,
    /// When the settings window is closed, stay in the tray (true) or quit (false).
    close_to_tray: bool,
}
impl Default for AppSettings {
    fn default() -> Self {
        AppSettings { idle_minutes: 5, halo: HaloSettings::default(), close_to_tray: true }
    }
}

// Add version: String to UiSnapshot, with version: env!("CARGO_PKG_VERSION").to_string() in from()

/// Write a validated keymap to the config file (normalized JSON) and send it to the runtime; save_keymap / import / default / from device all go through here.
fn install_keymap(state: &App, map: HostKeymap) -> Result<serde_json::Value, String> {
    let normalized: serde_json::Value =
        serde_json::from_slice(&map.to_json().map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    let text = serde_json::to_string_pretty(&normalized).map_err(|e| e.to_string())?;
    std::fs::write(&state.config_path, text).map_err(|e| format!("Failed to write {}: {e}", state.config_path.display()))?;
    let guard = state.service.lock().map_err(|e| e.to_string())?;
    let service = guard.as_ref().ok_or("The service is not running")?;
    if !service.send(Command::SetKeymap(map)) {
        return Err("The device thread has exited".into());
    }
    Ok(normalized)
}

#[tauri::command]
async fn import_keymap(app: AppHandle, state: State<'_, App>) -> Result<Option<serde_json::Value>, String> {
    use tauri_plugin_dialog::DialogExt;
    let handle = app.clone();
    let picked = tauri::async_runtime::spawn_blocking(move || {
        handle.dialog().file().add_filter("JSON", &["json"]).blocking_pick_file()
    })
    .await
    .map_err(|e| e.to_string())?;
    let Some(file) = picked else { return Ok(None) };
    let path = file.into_path().map_err(|e| e.to_string())?;
    let bytes = std::fs::read(&path).map_err(|e| format!("Failed to read {}: {e}", path.display()))?;
    let map = HostKeymap::from_json(&bytes).map_err(|e| e.to_string())?;
    install_keymap(&state, map).map(Some)
}

#[tauri::command]
async fn export_keymap(app: AppHandle, state: State<'_, App>) -> Result<Option<String>, String> {
    use tauri_plugin_dialog::DialogExt;
    let handle = app.clone();
    let picked = tauri::async_runtime::spawn_blocking(move || {
        handle.dialog().file().add_filter("JSON", &["json"]).set_file_name("keymap.json").blocking_save_file()
    })
    .await
    .map_err(|e| e.to_string())?;
    let Some(file) = picked else { return Ok(None) };
    let target = file.into_path().map_err(|e| e.to_string())?;
    std::fs::copy(&state.config_path, &target).map_err(|e| format!("Failed to write {}: {e}", target.display()))?;
    Ok(Some(target.display().to_string()))
}

#[tauri::command]
fn load_default_keymap(state: State<'_, App>) -> Result<serde_json::Value, String> {
    install_keymap(&state, HostKeymap::default_keymap())
}

#[tauri::command]
async fn keymap_from_device(state: State<'_, App>) -> Result<serde_json::Value, String> {
    let replies = ask(&state, Command::ReadKeys, 12)??;
    let bindings: Vec<(u8, Vec<halokey_host::KeyEntry>)> = replies
        .into_iter()
        .map(|r| (r.index, r.entries.iter().map(|e| halokey_host::KeyEntry { kind: e.kind.byte(), code: e.code }).collect()))
        .collect();
    let map = HostKeymap::from_device_bindings(&bindings).map_err(|e| e.to_string())?;
    install_keymap(&state, map)
}

/// Pick the Vibe Key input source from the output of `pactl list sources short` (name contains AU05, excluding .monitor).
fn pick_vibe_source(list: &str) -> Option<String> {
    list.lines()
        .filter_map(|l| l.split('\t').nth(1))
        .find(|n| n.contains("AU05") && !n.ends_with(".monitor"))
        .map(str::to_string)
}

/// Linux: make the Vibe Key the system default input (both PipeWire and PulseAudio understand pactl).
#[tauri::command]
async fn set_default_audio_input() -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(|| {
        let out = std::process::Command::new("pactl")
            .args(["list", "sources", "short"])
            .output()
            .map_err(|e| format!("pactl not found: {e}"))?;
        let name = pick_vibe_source(&String::from_utf8_lossy(&out.stdout))
            .ok_or("Vibe Key microphone not found (is the key unit on, and is capture enabled?)")?;
        let status = std::process::Command::new("pactl")
            .args(["set-default-source", &name])
            .status()
            .map_err(|e| e.to_string())?;
        if !status.success() {
            return Err("pactl set-default-source failed".to_string());
        }
        Ok(name)
    })
    .await
    .map_err(|e| e.to_string())?
}
```

Replace the "write to disk + SetKeymap" passage of `save_keymap` with `install_keymap(&state, map).map(|_| ())` (keeping the eprintln part). `halokey_host::KeyEntry` is a plain struct `{ kind: u8, code: u8 }` (`action.rs:11`), constructed directly as a literal; for `from_device_bindings(&[(u8, Vec<KeyEntry>)])` see `keymap.rs:203`.

`on_window_event`:

```rust
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                if window.label() == "main" {
                    let close_to_tray = load_settings(&window.state::<App>().config_path).close_to_tray;
                    if close_to_tray {
                        api.prevent_close();
                        let _ = window.hide();
                    } else {
                        window.app_handle().exit(0);
                    }
                }
            }
```

Remove `set_idle_minutes` from `generate_handler!` and add `import_keymap, export_keymap, load_default_keymap, keymap_from_device, set_default_audio_input`; add `.plugin(tauri_plugin_dialog::init())` before `.invoke_handler`; delete the `set_idle_minutes` function.

- [ ] **Step 4: Verify** `cargo test -p halokey-app` (the 2 new tests pass), `cargo clippy --workspace --all-targets -- -D warnings`, `cd ui && npm run build && cd .. && cargo build --release -p halokey-app`.
- [ ] **Step 5: Commit** `git add -A apps Cargo.lock && git commit -m "feat(app): keymap import/export/default/from-device, default audio input, close-to-tray setting"`.

---

### Task 2: Frontend bridge — new commands, mocks and types

**Files:**
- Modify: `ui/src/lib/tauri.ts`
- Test: `ui/src/lib/__tests__/tauri.test.ts`

**Interfaces (Produces):**
```ts
export type AppSettings = { idleMinutes: number; halo: HaloSettings; closeToTray: boolean };
UiSnapshot.version: string
api.setLighting(l: UiLighting): Promise<UiLighting>
api.setSleepDelay(seconds: number): Promise<number>
api.setStandbyDelay(seconds: number): Promise<number>
api.setMicEnabled(enabled: boolean): Promise<boolean>        // returns the read-back value
api.setNoiseReduction(level: 0 | 1): Promise<number>
api.setDefaultAudioInput(): Promise<string>
api.readDeviceKeys(): Promise<[number, [number, number][]][]>
api.writeDeviceKeys(): Promise<string[]>
api.importKeymap(): Promise<HostKeymap | null>
api.exportKeymap(): Promise<string | null>
api.loadDefaultKeymap(): Promise<HostKeymap>
api.keymapFromDevice(): Promise<HostKeymap>
```
Mocks: `setLighting` passes the value back and records it in `mockInfo.lighting`; `setMicEnabled(true)` returns **false** (simulating the hardware); `setNoiseReduction` passes the value back; `readDeviceKeys` returns the six factory slots `[[0,[[2,1]]],[1,[[2,0x28]]],[2,[[2,0x29]]],[3,[[2,0x46]]],[4,[[2,0x4f]]],[5,[[2,0x2a]]]]`; `writeDeviceKeys` returns `["Control 0: written"]`; `importKeymap` returns a copy of `memory`; `exportKeymap` returns `"/tmp/keymap.json"`; `loadDefaultKeymap` returns a `HostKeymap` with the six factory keys (`controls` has six items whose press is 0x01/0x28/0x29/0x46/0x4f/0x2a respectively; `version` is decided by Rust, and the mock writes 5) and writes it into `memory`; `keymapFromDevice` does the same; `setDefaultAudioInput` returns `"alsa_input.usb-AU05_mock"`. The patch type of `setSettings` gains `closeToTray?: boolean`. `api.setIdleMinutes` is deleted (Settings uses `setSettings({ idleMinutes })` instead).

- [ ] **Step 1: Write the failing tests (append)**

```ts
  it("mock device writes round-trip, and the mic mirrors the hardware quirk", async () => {
    expect(await api.setSleepDelay(7200)).toBe(7200);
    expect(await api.setStandbyDelay(120)).toBe(120);
    expect(await api.setNoiseReduction(0)).toBe(0);
    expect(await api.setMicEnabled(true)).toBe(false); // the hardware acknowledges but still reads back off
    const info = await api.deviceInfo();
    const lit = await api.setLighting({ ...info.lighting!, mode: 1, brightness: 7 });
    expect(lit.mode).toBe(1);
    expect((await api.deviceInfo()).lighting!.brightness).toBe(7);
    expect((await api.readDeviceKeys()).map(([i]) => i)).toEqual([0, 1, 2, 3, 4, 5]);
    expect(await api.setDefaultAudioInput()).toContain("AU05");
  });
  it("mock keymap file actions replace the stored keymap", async () => {
    const def = await api.loadDefaultKeymap();
    expect(def.controls.map((c) => c.press[0]!.code)).toEqual([0x01, 0x28, 0x29, 0x46, 0x4f, 0x2a]);
    expect((await api.getKeymap()).halos).toBeUndefined();
    const fromDev = await api.keymapFromDevice();
    expect(fromDev.controls).toHaveLength(6);
    expect(await api.exportKeymap()).toBe("/tmp/keymap.json");
    expect((await api.importKeymap())!.controls).toHaveLength(6);
    const s = await api.setSettings({ closeToTray: false });
    expect(s.closeToTray).toBe(false);
  });
```

- [ ] **Step 2: Run and confirm they fail** `npx vitest run src/lib/__tests__/tauri.test.ts` → `api.setSleepDelay is not a function`.

- [ ] **Step 3: Implement (tauri.ts)**

```ts
export type AppSettings = { idleMinutes: number; halo: HaloSettings; closeToTray: boolean };
let mockSettings: AppSettings = { idleMinutes: 5, halo: { position: "pointer", timeoutSeconds: 4, size: "medium" }, closeToTray: true };
let mockInfo: UiDeviceInfo = { firmware: "4.4.2", dongleFirmware: "4.4.2", noiseReduction: [1, 64, 6, 232], lighting: { mode: 2, brightness: 14, lights: Array.from({ length: 4 }, () => ({ kind: 0, workTime: 10, breatheLevel: 3, breatheBrightness: 14, alwaysOnBrightness: 14 })) }, errors: [] };
let mockPower: UiPower = { standby: false, standbyDelay: 300, sleepDelay: 3600, micEnabled: false, noiseReduction: 1, errors: [] };
const FACTORY: [number, [number, number][]][] = [[0, [[2, 0x01]]], [1, [[2, 0x28]]], [2, [[2, 0x29]]], [3, [[2, 0x46]]], [4, [[2, 0x4f]]], [5, [[2, 0x2a]]]];
const factoryKeymap = (): HostKeymap => ({ version: 5, controls: FACTORY.map(([index, entries]) => ({ index, press: entries.map(([type, code]) => ({ type, code })) })) } as HostKeymap);
```

In `api` (the `UiSnapshot` mock gains `version: "0.1.0"`):

```ts
  deviceInfo: (): Promise<UiDeviceInfo> => isTauri() ? invoke("device_info") : Promise.resolve(JSON.parse(JSON.stringify(mockInfo))),
  powerInfo: (): Promise<UiPower> => isTauri() ? invoke("power_info") : Promise.resolve(JSON.parse(JSON.stringify(mockPower))),
  setLighting: (lighting: UiLighting): Promise<UiLighting> => { if (isTauri()) return invoke("set_lighting", { lighting }); mockInfo = { ...mockInfo, lighting: JSON.parse(JSON.stringify(lighting)) }; return Promise.resolve(lighting); },
  setSleepDelay: (seconds: number): Promise<number> => { if (isTauri()) return invoke("set_sleep_delay", { seconds }); mockPower.sleepDelay = seconds; return Promise.resolve(seconds); },
  setStandbyDelay: (seconds: number): Promise<number> => { if (isTauri()) return invoke("set_standby_delay", { seconds }); mockPower.standbyDelay = seconds; return Promise.resolve(seconds); },
  setMicEnabled: (enabled: boolean): Promise<boolean> => { if (isTauri()) return invoke("set_mic_enabled", { enabled }); mockPower.micEnabled = false; return Promise.resolve(false); },
  setNoiseReduction: (level: 0 | 1): Promise<number> => { if (isTauri()) return invoke("set_noise_reduction", { level }); mockPower.noiseReduction = level; return Promise.resolve(level); },
  setDefaultAudioInput: (): Promise<string> => isTauri() ? invoke("set_default_audio_input") : Promise.resolve("alsa_input.usb-AU05_mock-00.analog-stereo"),
  readDeviceKeys: (): Promise<[number, [number, number][]][]> => isTauri() ? invoke("read_device_keys") : Promise.resolve(JSON.parse(JSON.stringify(FACTORY))),
  writeDeviceKeys: (): Promise<string[]> => isTauri() ? invoke("write_device_keys") : Promise.resolve(["Control 0: written", "Control 1: written"]),
  importKeymap: (): Promise<HostKeymap | null> => isTauri() ? invoke("import_keymap") : Promise.resolve(JSON.parse(JSON.stringify(memory))),
  exportKeymap: (): Promise<string | null> => isTauri() ? invoke("export_keymap") : Promise.resolve("/tmp/keymap.json"),
  loadDefaultKeymap: (): Promise<HostKeymap> => { if (isTauri()) return invoke("load_default_keymap"); memory = factoryKeymap(); return Promise.resolve(JSON.parse(JSON.stringify(memory))); },
  keymapFromDevice: (): Promise<HostKeymap> => { if (isTauri()) return invoke("keymap_from_device"); memory = factoryKeymap(); return Promise.resolve(JSON.parse(JSON.stringify(memory))); },
```

Signature of `setSettings`: `(patch: { idleMinutes?: number; closeToTray?: boolean; halo?: Partial<HaloSettings> })`. Delete `setIdleMinutes`; for now change `changeIdle` in `Settings.svelte` to `await api.setSettings({ idleMinutes: idle })` (Task 3 rewrites that file, so this only keeps it compiling). If the `HostKeymap` type requires fields other than `version`, complete them according to the types in `ui/src/model/keymap.ts` (`ControlActionMap` in `controls` needs only `index` and `press`).

- [ ] **Step 4: Verify** `npm test && npm run check`.
- [ ] **Step 5: Commit** `git add ui && git commit -m "feat(ui): bridge for device writes and keymap file actions, with mocks"`.

---

### Task 3: Settings page — device write items (lighting, power, microphone, device keys, connection help, general)

**Files:**
- Modify: `ui/src/pages/Settings.svelte`, `ui/src/App.svelte`, `ui/src/lib/i18n.ts`
- Test: `ui/src/pages/__tests__/settings.test.svelte.ts`

**Interfaces:**
- `Settings` props: `{ snapshot: UiSnapshot | null; dirty?: boolean; hasBacklight?: boolean; onKeymapReplaced?: (map: HostKeymap) => void }` (the last two are used in Task 4 and declared here first).
- Inline errors: each card has a `rowError: Record<string, string>` keyed by row name (`"lighting" | "sleep" | "standby" | "mic" | "noise" | "audio" | "deviceKeys"`), and the error is shown on the right of the row in `<span class="h bad">`.
- Lighting card: when `hasBacklight` is true → mode and brightness are shown as text + the hint `t("由分层背光接管：各灯在键位页按 Layer 设置")`; otherwise the segments `[Off][All on][Work]` (`data-light-mode={0|1|2}`) + `<input type="range" data-role="all-on" min=0 max=20>`, where both changes call `api.setLighting({ ...info.lighting, mode, brightness })` and on success `info.lighting = return value`.
- Power card: sleep `<select data-role="sleep">` with options `[0 off, 3600, 7200, 10800, 14400]`, displayed as `Never / 1 hour … 4 hours`; standby `<select data-role="standby">` with options `[60, 120, 300, 600, 1800]` seconds.
- Microphone card: capture `<input class="switch" data-role="mic">`, hardware noise reduction `<input class="switch" data-role="noise">`; after a write, fill in the returned value, and if it differs from the requested one → `rowError.mic = t("设备未接受")`; the "Set as default input" button (`data-role="default-input"`) shows the source name on the right of the row on success (muted), and red text on failure.
- Vibe Key card: two new rows — "Device key table": buttons `Write to device` (`data-role="write-device"`, with the result list shown below the row) and `Read from device` (`data-role="read-device"`, showing six lines `control name → entriesLabel`); "Connection help": three items in a `<details>` (udev rule path `/etc/udev/rules.d/70-halokey.rules`, replug the receiver, press any key to wake up from standby). The `refresh` button stays.
- General card: new segments "On window close" `[Stay in tray][Quit]` (`data-close={"tray"|"quit"}`) → `api.setSettings({ closeToTray })`; the about line becomes `halokey {snapshot?.version ?? "—"} · {configPath}`.
- The idle time now goes through `api.setSettings({ idleMinutes })`.

- [ ] **Step 1: Write the failing tests (replace the whole of settings.test.svelte.ts)**

```ts
import { describe, it, expect, afterEach, vi } from "vitest";
import { mount, unmount, flushSync } from "svelte";
import Settings from "../Settings.svelte";
import { setLang } from "../../lib/i18n";
import type { UiSnapshot } from "../../lib/tauri";
import { api } from "../../lib/tauri";

let app: ReturnType<typeof mount> | undefined;
afterEach(() => { if (app) unmount(app); app = undefined; document.body.innerHTML = ""; vi.restoreAllMocks(); });
const tick = () => new Promise((r) => setTimeout(r, 0));
const settle = async () => { await tick(); await tick(); flushSync(); };
const snapshot: UiSnapshot = { connected: true, online: true, battery: [60, 3791, false], heartbeats: 12, echoes: 11, injected: 0, lastError: null, configPath: "/tmp/keymap.json", paused: false, standby: false, link: true, activeLayers: [], effectiveLighting: null, version: "0.1.0" };
const q = <T extends Element>(sel: string) => document.querySelector(sel) as T;
const change = (el: HTMLSelectElement, v: string) => { el.value = v; el.dispatchEvent(new Event("change", { bubbles: true })); };

describe("Settings page", () => {
  it("shows firmware, lighting, power and general cards from the bridge", async () => {
    setLang("zh");
    app = mount(Settings, { target: document.body, props: { snapshot } });
    await settle();
    const text = document.body.textContent ?? "";
    expect(text).toContain("4.4.2 / 4.4.2");
    expect(text).toContain("本体在线");
    expect(text).toContain("/tmp/keymap.json");
    expect(text).toContain("halokey 0.1.0");
    expect(q<HTMLSelectElement>("select[data-role=idle]").value).toBe("5");
    expect(q<HTMLSelectElement>("select[data-role=sleep]").value).toBe("3600");
    expect(q<HTMLSelectElement>("select[data-role=standby]").value).toBe("300");
  });
  it("writes global lighting unless layer backlight owns the lights", async () => {
    setLang("zh");
    const spy = vi.spyOn(api, "setLighting");
    app = mount(Settings, { target: document.body, props: { snapshot } });
    await settle();
    q<HTMLButtonElement>("button[data-light-mode='1']").click();
    await settle();
    expect(spy).toHaveBeenCalledTimes(1);
    expect(spy.mock.calls[0]![0].mode).toBe(1);
    expect(spy.mock.calls[0]![0].lights).toHaveLength(4);
    const range = q<HTMLInputElement>("input[data-role=all-on]");
    range.value = "7"; range.dispatchEvent(new Event("change", { bubbles: true }));
    await settle();
    expect(spy.mock.calls[1]![0].brightness).toBe(7);
    unmount(app); app = undefined; document.body.innerHTML = "";
    app = mount(Settings, { target: document.body, props: { snapshot, hasBacklight: true } });
    await settle();
    expect(document.querySelector("button[data-light-mode]")).toBeNull();
    expect(document.body.textContent).toContain("由分层背光接管");
  });
  it("writes power and mic settings, and reports a rejected mic write inline", async () => {
    setLang("zh");
    const sleep = vi.spyOn(api, "setSleepDelay");
    const standby = vi.spyOn(api, "setStandbyDelay");
    const noise = vi.spyOn(api, "setNoiseReduction");
    app = mount(Settings, { target: document.body, props: { snapshot } });
    await settle();
    change(q<HTMLSelectElement>("select[data-role=sleep]"), "7200");
    change(q<HTMLSelectElement>("select[data-role=standby]"), "120");
    await settle();
    expect(sleep).toHaveBeenCalledWith(7200);
    expect(standby).toHaveBeenCalledWith(120);
    const noiseSw = q<HTMLInputElement>("input[data-role=noise]");
    noiseSw.click(); await settle();
    expect(noise).toHaveBeenCalledWith(0);
    const mic = q<HTMLInputElement>("input[data-role=mic]");
    expect(mic.checked).toBe(false);
    mic.click(); await settle();
    expect(mic.checked).toBe(false); // still reads back off
    expect(document.body.textContent).toContain("设备未接受");
  });
  it("sets the system default input and shows the reason when it fails", async () => {
    setLang("zh");
    app = mount(Settings, { target: document.body, props: { snapshot } });
    await settle();
    q<HTMLButtonElement>("button[data-role=default-input]").click();
    await settle();
    expect(document.body.textContent).toContain("AU05");
    vi.spyOn(api, "setDefaultAudioInput").mockRejectedValue("Vibe Key microphone not found");
    q<HTMLButtonElement>("button[data-role=default-input]").click();
    await settle();
    expect(document.body.textContent).toContain("Vibe Key microphone not found");
  });
  it("reads and writes the device's own key table", async () => {
    setLang("zh");
    app = mount(Settings, { target: document.body, props: { snapshot } });
    await settle();
    q<HTMLButtonElement>("button[data-role=read-device]").click();
    await settle();
    expect(document.body.textContent).toContain("顶部按键");
    expect(document.body.textContent).toContain("Enter");
    q<HTMLButtonElement>("button[data-role=write-device]").click();
    await settle();
    expect(document.body.textContent).toContain("Control 0: written");
  });
  it("writes halo and close-to-tray settings through the bridge", async () => {
    setLang("zh");
    app = mount(Settings, { target: document.body, props: { snapshot } });
    await settle();
    ([...document.querySelectorAll("button")].find((b) => b.textContent?.trim() === "大") as HTMLButtonElement).click();
    await settle();
    expect((await api.getSettings()).halo.size).toBe("large");
    change(q<HTMLSelectElement>("select[data-role=halo-timeout]"), "10");
    await settle();
    expect((await api.getSettings()).halo.timeoutSeconds).toBe(10);
    q<HTMLButtonElement>("button[data-close='quit']").click();
    await settle();
    expect((await api.getSettings()).closeToTray).toBe(false);
    q<HTMLButtonElement>("button[data-close='tray']").click();
    await settle();
    expect((await api.getSettings()).closeToTray).toBe(true);
  });
});
```

- [ ] **Step 2: Run and confirm they fail** → `select[data-role=sleep]` is null, and so on.

- [ ] **Step 3: Implement Settings.svelte (replace the script and template; add styles on top of the existing ones)**

```svelte
<script lang="ts">
  import { onMount } from "svelte";
  import { t, lang, setLang, colon, type Lang } from "../lib/i18n";
  import { api, type UiSnapshot, type UiDeviceInfo, type UiPower, type HaloSettings, type UiLighting } from "../lib/tauri";
  import Icon from "../components/Icon.svelte";
  import { getTheme, setTheme, type Theme } from "../lib/theme";
  import { entriesLabel, CONTROL_NAMES } from "../model/labels";
  import type { HostKeymap } from "../model/keymap";

  let { snapshot, dirty = false, hasBacklight = false, onKeymapReplaced }: { snapshot: UiSnapshot | null; dirty?: boolean; hasBacklight?: boolean; onKeymapReplaced?: (map: HostKeymap) => void } = $props();
  let info = $state<UiDeviceInfo | null>(null);
  let power = $state<UiPower | null>(null);
  let idle = $state(5);
  let autostart = $state(false);
  let closeToTray = $state(true);
  let note = $state("");
  let halo = $state<HaloSettings>({ position: "pointer", timeoutSeconds: 4, size: "medium" });
  let theme = $state<Theme>(getTheme());
  /** One error per row (§9: red text in the row, no popup). */
  let rowError = $state<Record<string, string>>({});
  let audioSource = $state("");
  let deviceKeys = $state<[number, [number, number][]][] | null>(null);
  let writeReport = $state<string[]>([]);
  const THEMES: [Theme, string][] = [["system", "跟随系统"], ["dark", "深色"], ["light", "浅色"]];
  const SIZES: [HaloSettings["size"], string][] = [["small", "小"], ["medium", "中"], ["large", "大"]];
  const IDLE = [0, 1, 5, 10, 15, 30, 60];
  const SLEEP = [0, 3600, 7200, 10800, 14400];
  const STANDBY = [60, 120, 300, 600, 1800];
  const modeName = ["全灭", "全亮", "工作"];
  const onOff = (v: boolean | number | null | undefined) => (v == null ? "—" : v ? `● ${t("已开启")}` : `○ ${t("已关闭")}`);
  const sleepLabel = (s: number) => (s === 0 ? t("永不") : `${s / 3600} ${t("小时")}`);

  async function load() {
    try { [info, power] = await Promise.all([api.deviceInfo(), api.powerInfo()]); } catch (e) { note = String(e); }
    try { const s = await api.getSettings(); idle = s.idleMinutes; halo = s.halo; closeToTray = s.closeToTray; autostart = await api.getAutostart(); } catch { /* mock */ }
  }
  onMount(load);

  /** Run one device write: on success clear the row's error and hand the read-back value to apply; on failure put the error in that row. */
  async function write<T>(row: string, run: () => Promise<T>, apply: (v: T) => void) {
    try { apply(await run()); rowError = { ...rowError, [row]: "" }; }
    catch (e) { rowError = { ...rowError, [row]: String(e) }; }
  }
  const setLightingGlobal = (patch: Partial<Pick<UiLighting, "mode" | "brightness">>) => {
    if (!info?.lighting) return;
    const desired = { ...info.lighting, ...patch };
    return write("lighting", () => api.setLighting(desired), (l) => { if (info) info = { ...info, lighting: l }; });
  };
  const setSleep = (s: number) => write("sleep", () => api.setSleepDelay(s), (v) => { if (power) power = { ...power, sleepDelay: v }; });
  const setStandby = (s: number) => write("standby", () => api.setStandbyDelay(s), (v) => { if (power) power = { ...power, standbyDelay: v }; });
  const setMic = (on: boolean) => write("mic", () => api.setMicEnabled(on), (v) => {
    if (power) power = { ...power, micEnabled: v };
    if (v !== on) rowError = { ...rowError, mic: t("设备未接受") };
  });
  const setNoise = (on: boolean) => write("noise", () => api.setNoiseReduction(on ? 1 : 0), (v) => { if (power) power = { ...power, noiseReduction: v }; });
  const setDefaultInput = () => write("audio", () => api.setDefaultAudioInput(), (name) => { audioSource = name; });
  const readDevice = () => write("deviceKeys", () => api.readDeviceKeys(), (k) => { deviceKeys = k; writeReport = []; });
  const writeDevice = () => write("deviceKeys", () => api.writeDeviceKeys(), (r) => { writeReport = r; deviceKeys = null; });
  async function changeIdle(e: Event) {
    idle = Number((e.target as HTMLSelectElement).value);
    try { await api.setSettings({ idleMinutes: idle }); } catch (err) { note = String(err); }
  }
  async function setHalo(patch: Partial<HaloSettings>) {
    try { halo = (await api.setSettings({ halo: patch })).halo; rowError = { ...rowError, halo: "" }; } catch (e) { rowError = { ...rowError, halo: String(e) }; }
  }
  async function setClose(tray: boolean) {
    try { closeToTray = (await api.setSettings({ closeToTray: tray })).closeToTray; } catch (e) { note = String(e); }
  }
  async function changeAutostart() {
    try { autostart = await api.setAutostart(autostart); } catch (e) { note = String(e); }
  }
</script>

<div class="page">
  <div class="ph"><h2>{t("设置")}</h2><label class="lang"><Icon name="globe" size={15} /> {t("界面语言")} <select value={lang()} onchange={(e) => setLang((e.target as HTMLSelectElement).value as Lang)}><option value="en">English</option><option value="zh">简体中文</option><!-- i18n-ignore: the language's own name --><option value="ja">日本語</option></select></label></div>

  <section class="card">
    <h3>{t("Vibe Key")} <span class="r"><button onclick={load}>{t("刷新状态")}</button></span></h3>
    <div class="row"><span class="k">{t("状态")}</span><span class="v">{snapshot?.connected ? "● " + (snapshot.online === false ? t("本体离线") : t("本体在线")) : "○ " + t("未连接")}{#if snapshot?.battery} · <Icon name="battery" size={15} level={snapshot.battery[0]} /> {snapshot.battery[0] ?? "?"}% · {snapshot.battery[1]} mV{/if}</span><span class="h">{t("心跳")} {snapshot?.heartbeats ?? 0} · {t("回显")} {snapshot?.echoes ?? 0}</span></div>
    <div class="row"><span class="k">{t("固件")}</span><span class="v mono">{info?.firmware ?? "—"} / {info?.dongleFirmware ?? "—"}</span></div>
    <div class="row"><span class="k">{t("空闲后交还控制")}</span><span class="v"><select data-role="idle" value={String(idle)} onchange={changeIdle}>{#each IDLE as m}<option value={String(m)}>{m === 0 ? t("永不") : `${m} ${t("分钟")}`}</option>{/each}</select></span></div>
    <div class="row"><span class="k">{t("设备自身键位")}</span><span class="v"><button data-role="write-device" disabled={!snapshot?.connected} onclick={writeDevice}>{t("写入设备")}</button><button data-role="read-device" disabled={!snapshot?.connected} onclick={readDevice}>{t("从设备读取")}</button></span>{#if rowError.deviceKeys}<span class="h bad">{rowError.deviceKeys}</span>{/if}</div>
    {#if deviceKeys}
      <ul class="keys">{#each deviceKeys as [index, entries]}<li><span class="k">{t(CONTROL_NAMES[index] ?? "")}</span><span class="mono">{entriesLabel(entries.map(([type, code]) => ({ type, code })))}</span></li>{/each}</ul>
    {/if}
    {#if writeReport.length}<ul class="keys">{#each writeReport as line}<li class="mono">{line}</li>{/each}</ul>{/if}
    <details class="help"><summary>{t("连接帮助")}</summary>
      <ol>
        <li>{t("Linux 需要 udev 规则")}{colon()}<span class="mono">/etc/udev/rules.d/70-halokey.rules</span>{t("（.deb 会自动安装；手装见 packaging/linux）")}</li>
        <li>{t("装好规则后重新插拔接收器")}</li>
        <li>{t("本体待机后按任意键唤醒；电源键长按会关机")}</li>
      </ol>
    </details>
  </section>

  <div class="two">
    <section class="card">
      <h3>{t("灯光")}</h3>
      {#if hasBacklight}
        <div class="row"><span class="k">{t("灯光模式")}</span><span class="v">{info?.lighting ? t(modeName[info.lighting.mode] ?? "—") : "—"}</span></div>
        <div class="row"><span class="k">{t("全亮亮度")}</span><span class="v mono">{info?.lighting?.brightness ?? "—"} / 20</span></div>
        <div class="row"><span class="k"></span><span class="v muted">{t("由分层背光接管：各灯在键位页按 Layer 设置")}</span></div>
      {:else}
        <div class="row"><span class="k">{t("灯光模式")}</span><span class="v"><span class="seg">{#each [0, 1, 2] as m}<button data-light-mode={m} class:on={info?.lighting?.mode === m} disabled={!info?.lighting} onclick={() => setLightingGlobal({ mode: m })}>{t(modeName[m]!)}</button>{/each}</span></span>{#if rowError.lighting}<span class="h bad">{rowError.lighting}</span>{/if}</div>
        <div class="row"><span class="k">{t("全亮亮度")}</span><span class="v"><input type="range" data-role="all-on" min="0" max="20" value={info?.lighting?.brightness ?? 0} disabled={!info?.lighting} onchange={(e) => setLightingGlobal({ brightness: Number((e.target as HTMLInputElement).value) })} /><span class="mono">{info?.lighting?.brightness ?? "—"} / 20</span></span></div>
        <div class="row"><span class="k"></span><span class="v muted">{t("各灯效果在键位页按 Layer 设置")}</span></div>
      {/if}
    </section>
    <section class="card">
      <h3>{t("麦克风")}</h3>
      <div class="row"><span class="k">{t("收音")}</span><span class="v"><input class="switch" type="checkbox" data-role="mic" aria-label={t("收音")} checked={!!power?.micEnabled} disabled={!power} onchange={(e) => setMic((e.target as HTMLInputElement).checked)}></span>{#if rowError.mic}<span class="h bad">{rowError.mic}</span>{/if}</div>
      <div class="row"><span class="k">{t("硬件降噪")}</span><span class="v"><input class="switch" type="checkbox" data-role="noise" aria-label={t("硬件降噪")} checked={!!power?.noiseReduction} disabled={!power} onchange={(e) => setNoise((e.target as HTMLInputElement).checked)}></span>{#if rowError.noise}<span class="h bad">{rowError.noise}</span>{/if}</div>
      <div class="row"><span class="k">{t("系统默认输入")}</span><span class="v"><button data-role="default-input" onclick={setDefaultInput}>{t("设为系统默认输入")}</button></span>{#if rowError.audio}<span class="h bad">{rowError.audio}</span>{:else if audioSource}<span class="h mono">{audioSource}</span>{/if}</div>
    </section>
  </div>

  <div class="two">
    <section class="card">
      <h3>{t("电源")}</h3>
      <div class="row"><span class="k">{t("休眠 / 自动关机")}</span><span class="v"><select data-role="sleep" value={String(power?.sleepDelay ?? 3600)} disabled={!power} onchange={(e) => setSleep(Number((e.target as HTMLSelectElement).value))}>{#each SLEEP as s}<option value={String(s)}>{sleepLabel(s)}</option>{/each}</select></span>{#if rowError.sleep}<span class="h bad">{rowError.sleep}</span>{/if}</div>
      <div class="row"><span class="k">{t("待机延时")}</span><span class="v"><select data-role="standby" value={String(power?.standbyDelay ?? 300)} disabled={!power} onchange={(e) => setStandby(Number((e.target as HTMLSelectElement).value))}>{#each STANDBY as s}<option value={String(s)}>{s} {t("秒")}</option>{/each}</select></span>{#if rowError.standby}<span class="h bad">{rowError.standby}</span>{/if}</div>
    </section>
    <section class="card">
      <h3>{t("光环转盘")}</h3>
      <div class="row"><span class="k">{t("出现位置")}</span><span class="v"><span class="seg">
        <button class:on={halo.position === "pointer"} onclick={() => setHalo({ position: "pointer" })}>{t("指针周围")}</button>
        <button class:on={halo.position === "center"} onclick={() => setHalo({ position: "center" })}>{t("屏幕中央")}</button></span></span></div>
      <div class="row"><span class="k">{t("自动关闭")}</span><span class="v"><select data-role="halo-timeout" value={String(halo.timeoutSeconds)} onchange={(e) => setHalo({ timeoutSeconds: Number((e.target as HTMLSelectElement).value) })}>{#each [2, 4, 6, 10] as s}<option value={String(s)}>{s} {t("秒")}</option>{/each}</select></span></div>
      <div class="row"><span class="k">{t("大小")}</span><span class="v"><span class="seg">
        {#each SIZES as [v, name]}<button class:on={halo.size === v} onclick={() => setHalo({ size: v })}>{t(name)}</button>{/each}</span></span>{#if rowError.halo}<span class="h bad">{rowError.halo}</span>{/if}</div>
    </section>
  </div>

  <!-- Task 4 inserts the "Keymap file" card here -->

  <section class="card">
    <h3>{t("通用")}</h3>
    <div class="row"><span class="k">{t("登录时启动")}</span><span class="v"><input class="switch" type="checkbox" data-role="autostart" aria-label={t("登录时启动")} bind:checked={autostart} onchange={changeAutostart}></span></div>
    <div class="row"><span class="k">{t("关闭窗口时")}</span><span class="v"><span class="seg">
      <button data-close="tray" class:on={closeToTray} onclick={() => setClose(true)}>{t("留在托盘")}</button>
      <button data-close="quit" class:on={!closeToTray} onclick={() => setClose(false)}>{t("退出")}</button></span></span></div>
    <div class="row"><span class="k">{t("外观")}</span><span class="v"><span class="seg">
      {#each THEMES as [v, name]}<button data-theme-choice={v} class:on={theme === v} onclick={() => { theme = v; setTheme(v); }}>{t(name)}</button>{/each}</span></span></div>
  </section>
  {#if note}<p class="bad">{note}</p>{/if}
  <p class="about mono">halokey {snapshot?.version ?? "—"} · {snapshot?.configPath ?? "—"}</p>
</div>
```

Append styles: `.keys { list-style: none; margin: 4px 0 6px 154px; padding: 0; display: flex; flex-direction: column; gap: 2px; font-size: 13px; } .keys li { display: flex; gap: 14px; } .keys .k { width: 100px; } .help { margin-top: 8px; font-size: 13px; color: var(--muted); } .help summary { cursor: pointer; } .help ol { margin: 6px 0 0; padding-left: 20px; } .h.bad { color: var(--bad); } .v input[type="range"] { width: 160px; }`; `.card h3 .r button` already has an outline style.

`App.svelte`: `<Settings {snapshot} dirty={draft.dirty} hasBacklight={!!draft.map?.lighting || (draft.map?.layers ?? []).some((l) => !!l.lighting)} onKeymapReplaced={(m) => { draft = loadSaved(initialDraft(), m); }} />`.

i18n (one entry each in EN / JA, same keys): `"设备自身键位": "Device key table" / "デバイス側のキー表"`, `"写入设备": "Write to device" / "デバイスに書き込む"`, `"从设备读取": "Read from device" / "デバイスから読む"`, `"连接帮助": "Connection help" / "接続のヘルプ"`, `"Linux 需要 udev 规则": "Linux needs a udev rule" / "Linux では udev ルールが必要です"`, `"（.deb 会自动安装；手装见 packaging/linux）": " (the .deb installs it; see packaging/linux for manual setup)" / "（.deb が自動で入れます。手動は packaging/linux 参照）"`, `"装好规则后重新插拔接收器": "Replug the receiver after installing the rule" / "ルールを入れたらレシーバーを挿し直す"`, `"本体待机后按任意键唤醒；电源键长按会关机": "Press any key to wake the unit from standby; holding the power key turns it off" / "スタンバイ中は任意のキーで復帰。電源キー長押しは電源オフ"`, `"由分层背光接管：各灯在键位页按 Layer 设置": "Owned by layer backlight: set each light per layer on the Keymap page" / "レイヤーのバックライトが管理中：各ライトはキーマップページでレイヤーごとに設定"`, `"设备未接受": "Device did not accept it" / "デバイスが受け付けませんでした"`, `"系统默认输入": "System default input" / "システム既定の入力"`, `"设为系统默认输入": "Set as default input" / "既定の入力にする"`, `"小时": "h" / "時間"`, `"关闭窗口时": "On window close" / "ウィンドウを閉じたとき"`, `"留在托盘": "Stay in tray" / "トレイに残す"`, `"退出": "Quit" / "終了"`. Delete the no longer used `"其余写入项在后续计划中补全"` (from both EN and JA).

- [ ] **Step 4: Verify** `npm test && npm run check && npm run build`; in the browser mock, click the lighting mode to "All on", change sleep to 2 hours, and click the capture switch once to see the red text.
- [ ] **Step 5: Commit** `git add ui && git commit -m "feat(ui): settings page writes lighting, power, mic, device keys and close behaviour"`.

---

### Task 4: Settings page — keymap file card (import / export / load default / generate from device)

**Files:**
- Modify: `ui/src/pages/Settings.svelte`, `ui/src/lib/i18n.ts`
- Test: `ui/src/pages/__tests__/settings.test.svelte.ts` (append)

**Interfaces (Consumes):** `api.importKeymap / exportKeymap / loadDefaultKeymap / keymapFromDevice` from Task 2; the props `dirty / onKeymapReplaced` from Task 3.

- "Keymap file" card: summary row (`Current file` path in mono); an action row with four buttons: `Import…` (`data-role="import"`), `Export…` (`data-role="export"`), `Load default keymap` (`data-role="load-default"`), `Build from device keys` (`data-role="from-device"`). When `dirty` is true, the three buttons import / load default / from device are disabled, with the hint `t("先保存或撤销键位页的改动")` on the right; export is unaffected.
- Results: import / default / device succeeds → `onKeymapReplaced(map)` + muted inline `t("已替换键位文件")`; cancelled (`null`) → nothing is shown; failure → red text in the row. Export succeeds → muted `Exported to {path}`; cancelled → no message.

- [ ] **Step 1: Write the failing tests (append to settings.test.svelte.ts)**

```ts
  it("replaces the keymap file from import / default / device, and guards unsaved edits", async () => {
    setLang("zh");
    const replaced: unknown[] = [];
    app = mount(Settings, { target: document.body, props: { snapshot, onKeymapReplaced: (m: unknown) => replaced.push(m) } });
    await settle();
    q<HTMLButtonElement>("button[data-role=load-default]").click();
    await settle();
    expect(replaced).toHaveLength(1);
    expect(document.body.textContent).toContain("已替换键位文件");
    vi.spyOn(api, "importKeymap").mockResolvedValue(null);
    q<HTMLButtonElement>("button[data-role=import]").click();
    await settle();
    expect(replaced).toHaveLength(1);
    vi.spyOn(api, "importKeymap").mockRejectedValue("The keymap file needs six controls");
    q<HTMLButtonElement>("button[data-role=import]").click();
    await settle();
    expect(replaced).toHaveLength(1);
    expect(document.body.textContent).toContain("six controls");
    vi.spyOn(api, "exportKeymap").mockResolvedValue(null);
    q<HTMLButtonElement>("button[data-role=export]").click();
    await settle();
    expect(document.body.textContent).not.toContain("已导出");
    vi.spyOn(api, "exportKeymap").mockResolvedValue("/home/u/keymap.json");
    q<HTMLButtonElement>("button[data-role=export]").click();
    await settle();
    expect(document.body.textContent).toContain("/home/u/keymap.json");
    unmount(app); app = undefined; document.body.innerHTML = "";
    app = mount(Settings, { target: document.body, props: { snapshot, dirty: true } });
    await settle();
    expect(q<HTMLButtonElement>("button[data-role=import]").disabled).toBe(true);
    expect(q<HTMLButtonElement>("button[data-role=from-device]").disabled).toBe(true);
    expect(q<HTMLButtonElement>("button[data-role=export]").disabled).toBe(false);
    expect(document.body.textContent).toContain("先保存或撤销键位页的改动");
  });
```

- [ ] **Step 2: Run and confirm they fail** → `button[data-role=load-default]` is null.

- [ ] **Step 3: Implement**

Append to the script:

```ts
  let fileNote = $state("");
  let fileError = $state("");
  async function replaceWith(run: () => Promise<HostKeymap | null>) {
    fileNote = ""; fileError = "";
    try {
      const map = await run();
      if (!map) return;
      onKeymapReplaced?.(map);
      fileNote = t("已替换键位文件");
    } catch (e) { fileError = String(e); }
  }
  async function exportFile() {
    fileNote = ""; fileError = "";
    try { const p = await api.exportKeymap(); if (p) fileNote = `${t("已导出到")} ${p}`; } catch (e) { fileError = String(e); }
  }
```

Insert into the template before the "General" card:

```svelte
  <section class="card">
    <h3>{t("键位配置")}</h3>
    <div class="row"><span class="k">{t("当前文件")}</span><span class="v mono">{snapshot?.configPath ?? "—"}</span></div>
    <div class="row"><span class="k"></span><span class="v wrap">
      <button data-role="import" disabled={dirty} onclick={() => replaceWith(api.importKeymap)}>{t("导入…")}</button>
      <button data-role="export" onclick={exportFile}>{t("导出…")}</button>
      <button data-role="load-default" disabled={dirty} onclick={() => replaceWith(api.loadDefaultKeymap)}>{t("载入默认键位")}</button>
      <button data-role="from-device" disabled={dirty || !snapshot?.connected} onclick={() => replaceWith(api.keymapFromDevice)}>{t("从设备键位生成")}</button>
    </span>{#if dirty}<span class="h">{t("先保存或撤销键位页的改动")}</span>{:else if fileError}<span class="h bad">{fileError}</span>{:else if fileNote}<span class="h">{fileNote}</span>{/if}</div>
  </section>
```

Style: `.v.wrap { flex-wrap: wrap; }`. i18n: `"导入…": "Import…" / "インポート…"`, `"导出…": "Export…" / "エクスポート…"`, `"载入默认键位": "Load default keymap" / "既定のキーマップを読み込む"`, `"从设备键位生成": "Build from device keys" / "デバイスのキー表から作る"`, `"先保存或撤销键位页的改动": "Save or discard the Keymap page's changes first" / "先にキーマップページの変更を保存するか破棄してください"`, `"已替换键位文件": "Keymap file replaced" / "キーマップファイルを置き換えました"`, `"已导出到": "Exported to" / "エクスポート先"`.

- [ ] **Step 4: Verify** `npm test && npm run check && npm run build`.
- [ ] **Step 5: Commit** `git add ui && git commit -m "feat(ui): keymap file card with import, export, default and device-derived keymaps"`.

---

### Task 5: Documentation and screenshots

**Files:**
- Modify: `docs/03-config-format.md`, `docs/03-config-format.zh.md`, `README.md`, `README.zh.md`
- Create: `docs/screenshots/keymap-en.png`, `docs/screenshots/keymap-zh.png`, `docs/screenshots/settings-en.png`

- [ ] **Step 1: Screenshots** (Vite dev server 5177, mock data, dark, viewport 1100×760): open `http://127.0.0.1:5177/` with Playwright, refresh after `localStorage.setItem("halokey.lang","en")`, and save a screenshot of the keymap page as `docs/screenshots/keymap-en.png`; switch to the settings page and capture `settings-en.png`; then set the language to zh and capture `keymap-zh.png`. Keep the files within 200 KB with `pngquant` (as is if it is not installed).

- [ ] **Step 2: README**: insert one image at the start of the `## Try it now` section in each version (English `![Keymap page](docs/screenshots/keymap-en.png)`, Chinese `![键位页](docs/screenshots/keymap-zh.png)`); add a sentence at the end of the same section: EN "The Settings page writes lighting, power, microphone and the device's own key table directly, and can import / export the keymap file or rebuild it from the device." / ZH "设置页可直接写灯光、电源、麦克风与设备自身键位，也能导入 / 导出键位文件或从设备重建。"

- [ ] **Step 3: Configuration format document**: add `## 6. settings.json` at the end of `docs/03-config-format.md`:

```markdown
## 6. settings.json

Application preferences live next to the keymap in `settings.json` and never enter the keymap file:

| Key | Value | Default |
|---|---|---|
| `idleMinutes` | minutes of inactivity before halokey hands the device back to its own firmware; `0` = never | `5` |
| `halo.position` | `pointer` or `center` | `pointer` |
| `halo.timeoutSeconds` | seconds before the halo wheel closes | `4` |
| `halo.size` | `small`, `medium`, `large` | `medium` |
| `closeToTray` | closing the settings window hides it to the tray (`true`) or quits (`false`) | `true` |

Language and appearance are per-machine browser preferences, not part of this file.
```

The Chinese version has the same structure (header `键 / 值 / 默认`, last sentence "界面语言与外观是本机偏好，不进这个文件。").

- [ ] **Step 4: Validate** `python3 tools/check_docs.py` passes completely (relative links must resolve: the screenshot files are committed before the documents).
- [ ] **Step 5: Commit** `git add docs README.md README.zh.md && git commit -m "docs: settings.json reference, README screenshots of the new UI"`.

---

### Task 6: Version 0.1.0, .deb and hardware checklist

**Files:**
- Modify: `Cargo.toml` (workspace `version = "0.1.0"`), `apps/halokey/tauri.conf.json` (`"version": "0.1.0"`); the mock `version` in `ui/src/lib/tauri.ts` is already 0.1.0

- [ ] **Step 1: Version number** change both places to 0.1.0; `cargo build -p halokey-app` to update `Cargo.lock`; `cargo test --workspace`.
- [ ] **Step 2: Package** `cd ui && npm run build && cd .. && cargo tauri build --bundles deb 2>&1 | tail -5` → `target/release/bundle/deb/halokey_0.1.0_arm64.deb`; confirm in `dpkg-deb -c` that it contains `usr/lib/udev/rules.d/70-halokey.rules` and `usr/bin/halokey-app` (or `halokey`, whichever it actually is).
- [ ] **Step 3: Commit and push** `git add -A && git commit -m "chore: release 0.1.0" && git push origin main`.
- [ ] **Step 4: Hardware checklist (this machine, GNOME/X11; items needing the user's cooperation are marked 👤)**

1. Settings page → click lighting mode "All on": the three visible lights are solid; drag the brightness to 5: clearly dimmer; click "Work": back to the per-layer effects. Then add a backlight record to Layer 1 and save → the two lighting rows become read-only and show "Owned by layer backlight".
2. Change sleep to 2 hours and standby to 120 seconds: after refreshing the status, the read-back values match.
3. Turn on the capture switch: red text "Device did not accept it" on the right of the row, and the switch goes back to off (hardware behavior); turn hardware noise reduction off / on once each, and the read-back values match.
4. "Set as default input": `alsa_input.usb-AU05_…` appears on the right of the row, and `pactl get-default-source` agrees; click again after powering off the key unit: red text "Vibe Key microphone not found".
5. "Read from device": the six lines match the factory values (Invalid / Enter / Esc / Print Screen / → / ⌫); "Write to device": reports six lines, and after quitting halokey, pressing the keys directly (the device's own mapping) matches the base layer on the keymap page.
6. Export… to `~/Desktop/keymap-test.json`, and the file is readable; change `version` in the file to 99 and then Import… → rejected with red text, the original file unchanged; after changing it back the import succeeds and the keymap page refreshes.
7. Change a key on the keymap page without saving → the three replace buttons on the settings page are disabled with a hint; discarding restores them.
8. Load default keymap → the six controls on the keymap page return to factory; build from device keys → same as above (device table = factory).
9. For "On window close" choose "Quit" → after closing the window the tray icon disappears and the process exits; change back to "Stay in tray".
10. 👤 `sudo dpkg -i target/release/bundle/deb/halokey_0.1.0_arm64.deb`, start halokey from the application menu: the tray appears, the device connects, `ls /usr/lib/udev/rules.d/70-halokey.rules` exists; the about line shows 0.1.0.

---

## Self-check record

- Spec coverage: §6 the seven cards — Vibe Key (status / firmware / idle / device keys / connection help / refresh) → Task 3; "Disconnect" has no corresponding runtime command, so it is **not done** (recorded as a ruling); lighting → Task 3 (including the conclusion on the open item in §7); the three microphone items → Task 3 + Task 1; power → Task 3; the halo wheel was done in phase 3; the four keymap file items → Tasks 1 + 4; general (launch at login already exists, window close → Tasks 1 + 3, the theme was done in the design review, about → Task 3; "open log" has no log file, so it is **not done**); §8 new commands → Task 1; §9 red text in the row → Tasks 3/4; §11 cleanup: the old UI no longer exists, `check_docs` already skips `superpowers/`, the examples already contain `lighting`, and the remaining README screenshots → Task 5; §12 the remaining phase 5 items + phase 6 → this plan.
- Type consistency: the `api.*` names are defined in Task 2 and are the same in Tasks 3/4; `AppSettings.closeToTray` matches between Rust camelCase and TS; `UiSnapshot.version` has the same name on both sides; the `Settings` props `dirty / hasBacklight / onKeymapReplaced` are declared in Task 3 and used by both Task 4 and App; the `rowError` key names match between the template and the functions.
- The five Review Focus items: 1 → Task 1 validation before writing + Task 4 rejection test; 2 → Task 3 mic test; 3 → Task 3 `hasBacklight` test; 4 → Task 1 `pick_vibe_source` None test + Task 3 rejection test; 5 → Task 1 `Ok(None)` + Task 4 export cancel test.
- Parts without automated tests: the dialogs themselves, the `pactl` call, the `.deb` installation — hardware checklist items 4, 6, 10.

## Filled in after execution

- 2026-10-20, this machine, GNOME/X11: hardware checklist items 1–10 all passed (tested by the user). Two parts of the design were changed during execution: the global lighting mode became a master switch (with all off / all on the runtime does not touch the four lights, and in work mode the per-layer backlight applies), and the three mode buttons are always available; the "Capture" row was removed entirely — the `2a` flag cannot be changed (access bytes 00 / 02 / 04 are all only acknowledged without taking effect), nor does it reflect whether the microphone can record (recording works as usual when the flag is 0), see docs/02 §8.
- Other fixes along the way: key 1 in the default keymap is written as "no action" instead of the firmware's invalid code 0x01; the hints on the right of the settings page no longer squeeze the controls; the keymap file version is fixed at 6 (no longer interchangeable with olanzi); two experimental subcommands, `halokey raw` / `halokey mic --access`.
- For the review fixes and rulings, see the commit messages (a7df603..ea73ffc).
