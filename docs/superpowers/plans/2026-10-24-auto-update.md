# Automatic updates · Implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** After a new Release is published on GitHub, a halokey installed from a package (Linux deb, macOS .app, Windows NSIS / MSI) notifies the user, and once the user confirms it downloads, verifies, installs and restarts automatically; the release process produces signed update packages and `latest.json`; the tray menu and notifications follow the interface language.

**Architecture:** On the Rust side, add `update.rs` (state machine, pure logic, background check loop, download and install) and `text.rs` (trilingual text for the tray and notifications), using the Rust APIs of `tauri-plugin-updater` / `tauri-plugin-notification` / `tauri-plugin-opener`; the frontend gets its state only through the app's own commands and the `halokey-update` event. The settings file gains two sections, `lang` and `updates`. On the release side, change `release.yml` to "build + sign on each platform → the `publish` job generates `latest.json` with `tools/make_latest_json.py` → draft Release".

**Tech Stack:** Rust (Tauri 2.12, `tauri-plugin-updater` 2.14, `tauri-plugin-notification` 2.7, `tauri-plugin-opener` 2), Svelte 5 + vitest, Python 3 (standard library + unittest), GitHub Actions.

**Spec:** `docs/superpowers/specs/2026-10-24-auto-update-design.md` (the whole document; §2 experience, §3 architecture, §7 implementer's decisions, §8 settled items).

## Global Constraints

- When to check: once 30 seconds after startup, then every 6 hours; "Check for updates" on the settings page checks manually at any time. `updates.autoCheck` defaults to `true`; when it is off there are no startup or scheduled checks, and the manual button still works.
- Only one system notification per version; the version already notified is recorded in `updates.notifiedVersion` in `settings.json`.
- A failed check (background) is only logged: no notification, no error state; download / verification / installation errors appear only in the settings page status line.
- Stop the device service before installing (same as "Quit" in the tray: stop the heartbeat, hand control back to the firmware); after the authorization is cancelled or the installation fails, start the device service again and keep the app running.
- Ways of running that support automatic updates: `bundle_type()` is `Deb` / `Msi` / `Nsis`, or on macOS the executable is inside `.app/Contents/MacOS/` (on macOS `bundle_type()` returns `App` no matter what, so it cannot be the only criterion). Everything else (running from source, AppImage, Rpm) does not check and makes no network requests at all.
- `tauri.conf.json`: `bundle.createUpdaterArtifacts: true`; `plugins.updater.endpoints = ["https://github.com/jiangzhuo/halokey/releases/latest/download/latest.json"]`; `plugins.updater.windows.installMode = "passive"`; `plugins.updater.pubkey` = the content of the public key.
- `latest.json` keys: `linux-x86_64-deb`, `linux-aarch64-deb`, `darwin-aarch64-app`, `darwin-x86_64-app`, `windows-x86_64-nsis`, `windows-x86_64-msi`; do not write a bare `{os}-{arch}` key for Linux; do not write `notes`; fail if any platform is missing; `url` is `https://github.com/jiangzhuo/halokey/releases/download/vX.Y.Z/<file name>`, and `signature` is the content of the `.sig` file.
- Release notes: the settings page opens `https://github.com/jiangzhuo/halokey/releases/tag/vX.Y.Z` in the system browser.
- Releases: ship deb only (drop AppImage); package Linux on `ubuntu-22.04` (x86_64) and `ubuntu-22.04-arm` (aarch64); pushing a `v*` tag only creates a **draft** Release; `workflow_dispatch` is only a rehearsal and creates no Release; remove `--no-sign`; the private signing key comes from the secrets `TAURI_SIGNING_PRIVATE_KEY` / `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`.
- Language: `lang` in `settings.json` is `en` / `zh` / `ja`, and unknown values count as `en` (consistent with `resolveLang` in the interface); the tray menu and update notifications are shown in that language, and the tray menu is rebuilt immediately after switching the language.
- The private key and password never appear in chat, logs, commits or test samples; they exist only in `~/.tauri/` (mode 600) and the repository secrets.
- Code comments in English, commit messages in English, ending with `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`; README / docs changes are kept in sync in the Chinese and English versions, and `python3 tools/check_docs.py` is run.
- All new interface strings go through `t()`, and the EN / JA tables have the same key set; no Chinese literals are left in `.svelte` templates (enforced by `i18n.test.ts`).
- At the end of every task: `cd ui && npm test && npm run check && npm run build`, `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --locked` and `python3 tools/check_docs.py` are all green (from Task 6 on, also `python3 -m unittest discover -s tools/tests`).

## Review Focus

1. **Background check while offline or when GitHub is unreachable**: the user should not see any popup or red text, and the state goes back to `idle`; only a manual check shows the error. → Task 3 `after_check_error` test.
2. **On Linux, clicking install but cancelling in the authorization dialog**: the device service must recover, the app keeps running, and the settings page shows "Authorization cancelled; you can try again later" rather than a string of raw error text. → Task 3 `state_after_install_error` test (`AuthenticationFailed` → `Cancelled`); the failure branch of the Task 4 install flow restarts the service.
3. **An old or hand-edited `settings.json`** (without `lang` / `updates`, or with `lang` set to `"fr"`): the other settings must not be reset, and defaults are filled in. → Task 1 tests.
4. **Clicking "Download and install" repeatedly, or clicking install while a check is in progress**: there can be only one download. → Task 3 `can_install` test; Task 5 test that the button is disabled in `downloading` / `installing`.
5. **The server gives no total size during the download** (`total` is `null`): the progress shows only the MB downloaded, with no `NaN` and no division by zero. → Task 5 test: `downloading` + `total: null` shows `2.0 MB` and there is no `NaN` on the page.

---

## File structure

```
apps/halokey/Cargo.toml                 + tauri-plugin-updater = "2", tauri-plugin-notification = "2", tauri-plugin-opener = "2"
apps/halokey/tauri.conf.json            createUpdaterArtifacts, plugins.updater
apps/halokey/src/text.rs     (new)      Lang, resolve_lang, trilingual text for the tray and notifications
apps/halokey/src/update.rs   (new)      UpdateState, pure logic, Updates state, check / install / spawn_loop, commands
apps/halokey/src/main.rs                AppSettings.lang / updates; build_tray_menu / refresh_tray_menu; spawn_service;
                                        UiEvent::ShowUpdates; register plugins and commands; set_settings rebuilds the tray
ui/src/lib/tauri.ts                     UpdateState type, api.updateStatus / checkUpdate / installUpdate / openReleaseNotes,
                                        subscribeUpdate, AppSettings.lang / updates, mock
ui/src/components/UpdateCard.svelte (new) "Updates" section of the settings page
ui/src/pages/Settings.svelte            contains UpdateCard (id="updates")
ui/src/App.svelte                       sync the interface language to settings.json; the showUpdates event switches to the settings page
ui/src/lib/i18n.ts                      new strings (EN / JA)
tools/make_latest_json.py    (new)      generate latest.json, check version and platforms
tools/tests/test_make_latest_json.py (new)
.github/workflows/release.yml           matrix, signing, publish job
.github/workflows/docs.yml              run tools/tests
README.md / README.zh.md                installation and updates, release steps
docs/01-architecture.md (+zh)           milestone 5: automatic updates
AGENTS.md                               local `cargo tauri build` needs `--no-sign` or the private key
```

---

### Task 1: `lang` / `updates` sections in the settings file and the trilingual tray menu

**Files:**
- Create: `apps/halokey/src/text.rs`
- Modify: `apps/halokey/src/main.rs` (`AppSettings`, `merge_settings`, `set_settings`, the tray in `setup`, `on_menu_event`)
- Test: `mod tests` in `apps/halokey/src/text.rs` and `main.rs`

**Interfaces:**
- Produces (`text.rs`): `pub enum Lang { En, Zh, Ja }`; `pub fn resolve_lang(s: &str) -> Lang`; `pub struct TrayText { pub open: &'static str, pub quit: &'static str }`; `pub fn tray_text(lang: Lang) -> TrayText`; `pub fn install_update_label(lang: Lang, version: &str) -> String`; `pub fn update_notification(lang: Lang, version: &str) -> (String, String)` (title, body).
- Produces (`main.rs`): `struct UpdateSettings { auto_check: bool, notified_version: Option<String> }` (serde camelCase, `default`, `auto_check` defaults to `true`); new `AppSettings` fields `lang: String` (default `"en"`) and `updates: UpdateSettings`; `fn build_tray_menu(app: &AppHandle, lang: Lang, update: Option<&str>) -> tauri::Result<Menu<tauri::Wry>>` (menu item ids: `open`, `install-update` (only when `update` is `Some`), `quit`); `fn refresh_tray_menu(app: &AppHandle, update: Option<&str>)` (reads `lang` from the settings and replaces the menu of the tray whose id is `"tray"`).
- The `set_settings` signature becomes `fn set_settings(app: AppHandle, state: State<'_, App>, patch: serde_json::Value) -> Result<AppSettings, String>`; when the patch contains `lang` it calls `refresh_tray_menu` (the `update` argument is `None` until Task 4).

- [ ] **Step 1: Write the failing tests**

```rust
// text.rs
#[test]
fn unknown_language_falls_back_to_english() {
    assert!(matches!(resolve_lang("fr"), Lang::En));
    assert!(matches!(resolve_lang("ja"), Lang::Ja));
    assert_eq!(tray_text(Lang::Zh).open, "打开设置");
    assert_eq!(tray_text(Lang::En).quit, "Quit");
    assert_eq!(tray_text(Lang::Ja).open, "設定を開く");
    assert_eq!(install_update_label(Lang::En, "0.2.0"), "Install update v0.2.0…");
    assert!(update_notification(Lang::Zh, "0.2.0").0.contains("v0.2.0"));
}

// main.rs
#[test]
fn old_settings_files_keep_their_values_and_gain_defaults() {
    let merged = merge_settings(serde_json::json!({ "idleMinutes": 10, "lang": "fr" }), &serde_json::json!({})).unwrap();
    assert_eq!(merged.idle_minutes, 10);
    assert!(matches!(text::resolve_lang(&merged.lang), text::Lang::En));
    assert!(merged.updates.auto_check);
    assert_eq!(merged.updates.notified_version, None);
    let off = merge_settings(serde_json::json!({}), &serde_json::json!({ "updates": { "autoCheck": false } })).unwrap();
    assert!(!off.updates.auto_check);
    assert_eq!(serde_json::to_value(&off).unwrap()["updates"]["notifiedVersion"], serde_json::Value::Null);
}
```

- [ ] **Step 2: Run and confirm they fail**

Run: `cargo test -p halokey-app --locked`
Expected: compilation fails (the `text` module and the `updates` field do not exist).

- [ ] **Step 3: Implement**

Trilingual text in `text.rs` (English / Chinese / Japanese): tray `Open settings / 打开设置 / 設定を開く`, `Quit / 退出 / 終了`; install item `Install update v{v}… / 安装更新 v{v}… / アップデート v{v} をインストール…`; notification title `halokey v{v} is available / halokey v{v} 可以更新了 / halokey v{v} が利用可能です`, body `Open Settings to install it. / 打开设置即可安装。 / 設定を開いてインストールしてください。`. `main.rs`: add the fields to `AppSettings`; the tray menu in `setup` uses `build_tray_menu(…, resolve_lang(&settings.lang), None)` instead; `set_settings` calls `refresh_tray_menu(&app, None)` when the patch contains `lang`.

- [ ] **Step 4: Run and confirm they pass**

Run: `cargo test -p halokey-app --locked`
Expected: all PASS.

- [ ] **Step 5: Commit**

```bash
git add apps/halokey/src/text.rs apps/halokey/src/main.rs
git commit -m "feat(app): settings gain lang and updates; tray menu follows the interface language"
```

---

### Task 2: Sync the interface language to `settings.json`

**Files:**
- Modify: `ui/src/lib/tauri.ts` (`AppSettings` type, `setSettings` patch type, mock), `ui/src/App.svelte`
- Test: `ui/src/lib/__tests__/tauri.test.ts`, `ui/src/__tests__/app.test.svelte.ts`

**Interfaces:**
- Consumes: the `settings.json` fields `lang` and `updates` from Task 1.
- Produces: `AppSettings = { idleMinutes; halo; closeToTray; lang: "en" | "zh" | "ja"; updates: { autoCheck: boolean; notifiedVersion: string | null } }`; `setSettings(patch: { idleMinutes?; closeToTray?; halo?; lang?: Lang; updates?: { autoCheck?: boolean } })`.

- [ ] **Step 1: Write the failing tests**

```ts
// app.test.svelte.ts
it("syncs the interface language to settings on start and on change", async () => {
  const spy = vi.spyOn(api, "setSettings");
  render(App);
  await tick();
  expect(spy).toHaveBeenCalledWith({ lang: "en" });
  setLang("ja");
  await tick();
  expect(spy).toHaveBeenLastCalledWith({ lang: "ja" });
});
// tauri.test.ts
it("mock settings carry lang and updates defaults", async () => {
  resetMocks();
  const s = await api.getSettings();
  expect(s.lang).toBe("en");
  expect(s.updates).toEqual({ autoCheck: true, notifiedVersion: null });
});
```

- [ ] **Step 2: Run and confirm they fail**

Run: `cd ui && npx vitest run src/__tests__/app.test.svelte.ts src/lib/__tests__/tauri.test.ts`
Expected: FAIL (`setSettings` is not called; the mock has no `lang`).

- [ ] **Step 3: Implement**

Call `api.setSettings({ lang: lang() })` once in `onMount` of `App.svelte`, and once more in the `halokey-lang` event handler (on failure only `console.error`). Add `lang: "en"` and `updates: { autoCheck: true, notifiedVersion: null }` to the mock's `defaultSettings`, and make the `setSettings` mock merge `updates`.

- [ ] **Step 4: Run and confirm they pass**

Run: `cd ui && npm test && npm run check`
Expected: all PASS, 0 errors.

- [ ] **Step 5: Commit**

```bash
git add ui/src/lib/tauri.ts ui/src/App.svelte ui/src/__tests__/app.test.svelte.ts ui/src/lib/__tests__/tauri.test.ts
git commit -m "feat(ui): store the interface language in settings so the tray can follow it"
```

---

### Task 3: Update signing key, updater configuration and the pure logic of the update state

**Files:**
- Create: `apps/halokey/src/update.rs`
- Modify: `apps/halokey/Cargo.toml`, `apps/halokey/tauri.conf.json`, `apps/halokey/src/main.rs` (`mod update;`, register the three plugins)
- Test: `mod tests` in `update.rs`; the configuration test in `main.rs`

**Interfaces:**
- Produces (`update.rs`):

```rust
#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum UpdateState {
    Unsupported { reason: UnsupportedReason }, Idle, Checking, UpToDate,
    Available { version: String },
    Downloading { downloaded: u64, total: Option<u64> },
    Installing, Cancelled, Error { message: String },
}
#[derive(Serialize, Clone, Copy, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum UnsupportedReason { FromSource, Bundle }
pub const FIRST_CHECK_DELAY: Duration;   // 30 seconds
pub const CHECK_INTERVAL: Duration;      // 6 hours
pub fn unsupported_reason(bundle: Option<BundleType>, exe: &Path) -> Option<UnsupportedReason>;
pub fn should_notify(available: &str, notified: Option<&str>) -> bool;
pub fn after_check_error(manual: bool, message: String) -> UpdateState;
pub fn can_install(state: &UpdateState) -> bool;
pub fn state_after_install_error(err: &tauri_plugin_updater::Error) -> UpdateState;
pub fn release_notes_url(version: &str) -> String;
```

- [ ] **Step 1: Generate the update signing key (only on LittleBlack)**

Run:
```bash
mkdir -p ~/.tauri && chmod 700 ~/.tauri
openssl rand -base64 32 | tr -d '\n' > ~/.tauri/halokey-updater.key.password && chmod 600 ~/.tauri/halokey-updater.key.password
cargo tauri signer generate --ci -w ~/.tauri/halokey-updater.key -p "$(cat ~/.tauri/halokey-updater.key.password)"
chmod 600 ~/.tauri/halokey-updater.key
```
Expected: `~/.tauri/halokey-updater.key` and `.key.pub` exist. Do not copy the private key from the terminal output anywhere. When done, remind jiangzhuo in #halokey to back up `~/.tauri/halokey-updater.key*`.

- [ ] **Step 2: Write the failing tests**

```rust
// update.rs
#[test]
fn only_installed_packages_check_for_updates() {
    let plain = Path::new("/home/u/halokey/target/release/halokey-app");
    let app = Path::new("/Applications/halokey.app/Contents/MacOS/halokey-app");
    assert_eq!(unsupported_reason(Some(BundleType::Deb), plain), None);
    assert_eq!(unsupported_reason(Some(BundleType::Nsis), plain), None);
    assert_eq!(unsupported_reason(Some(BundleType::Msi), plain), None);
    assert_eq!(unsupported_reason(None, plain), Some(UnsupportedReason::FromSource));
    assert_eq!(unsupported_reason(Some(BundleType::AppImage), plain), Some(UnsupportedReason::Bundle));
    assert_eq!(unsupported_reason(Some(BundleType::Rpm), plain), Some(UnsupportedReason::Bundle));
    // bundle_type() on macOS is always App: check whether the path is inside a .app
    assert_eq!(unsupported_reason(Some(BundleType::App), app), None);
    assert_eq!(unsupported_reason(Some(BundleType::App), plain), Some(UnsupportedReason::FromSource));
}
#[test]
fn each_version_is_notified_once() {
    assert!(should_notify("0.2.0", None));
    assert!(should_notify("0.2.0", Some("0.1.1")));
    assert!(!should_notify("0.2.0", Some("0.2.0")));
}
#[test]
fn background_check_failures_stay_quiet() {
    assert_eq!(after_check_error(false, "offline".into()), UpdateState::Idle);
    assert_eq!(after_check_error(true, "offline".into()), UpdateState::Error { message: "offline".into() });
}
#[test]
fn install_only_starts_from_available() {
    assert!(can_install(&UpdateState::Available { version: "0.2.0".into() }));
    for s in [UpdateState::Idle, UpdateState::Checking, UpdateState::Installing, UpdateState::Downloading { downloaded: 1, total: None }] {
        assert!(!can_install(&s));
    }
}
#[test]
fn cancelled_authorization_is_not_an_error() {
    assert_eq!(state_after_install_error(&tauri_plugin_updater::Error::AuthenticationFailed), UpdateState::Cancelled);
}
#[test]
fn state_json_matches_the_frontend_contract() {
    assert_eq!(serde_json::to_value(UpdateState::Downloading { downloaded: 5, total: Some(9) }).unwrap(),
               serde_json::json!({ "state": "downloading", "downloaded": 5, "total": 9 }));
    assert_eq!(serde_json::to_value(UpdateState::Unsupported { reason: UnsupportedReason::FromSource }).unwrap(),
               serde_json::json!({ "state": "unsupported", "reason": "fromSource" }));
    assert_eq!(release_notes_url("0.2.0"), "https://github.com/jiangzhuo/halokey/releases/tag/v0.2.0");
}

// main.rs
#[test]
fn updater_is_configured_for_github_releases() {
    let conf = tauri_conf();
    assert_eq!(conf["bundle"]["createUpdaterArtifacts"], true);
    let up = &conf["plugins"]["updater"];
    assert_eq!(up["endpoints"], serde_json::json!(["https://github.com/jiangzhuo/halokey/releases/latest/download/latest.json"]));
    assert_eq!(up["windows"]["installMode"], "passive");
    assert!(up["pubkey"].as_str().is_some_and(|k| k.len() > 40));
}
```

- [ ] **Step 3: Run and confirm they fail**

Run: `cargo test -p halokey-app --locked`
Expected: compilation fails (the `update` module does not exist), and the configuration test fails.

- [ ] **Step 4: Implement**

Add the three plugins (`"2"`) to `Cargo.toml`; add the four entries from Global Constraints to `tauri.conf.json`, taking `pubkey` from the content of `~/.tauri/halokey-updater.key.pub`; register `tauri_plugin_updater::Builder::new().build()`, `tauri_plugin_notification::init()` and `tauri_plugin_opener::init()` in `main.rs`; write the functions above in `update.rs`: for `App`, `unsupported_reason` checks whether the path contains `.app/Contents/MacOS/`; `state_after_install_error` maps only `Error::AuthenticationFailed` (the variant name in 2.14.0, checked on docs.rs) to `Cancelled`, and everything else (including `DebInstallFailed` and `PackageInstallFailed`; the enum is `non_exhaustive`, so a wildcard branch is needed) to `Error { message: err.to_string() }`.

- [ ] **Step 5: Run and confirm they pass**

Run: `cargo test -p halokey-app --locked && cargo clippy --workspace --all-targets --locked -- -D warnings`
Expected: all PASS, no warnings.

- [ ] **Step 6: Commit**

```bash
git add apps/halokey/Cargo.toml Cargo.lock apps/halokey/tauri.conf.json apps/halokey/src/update.rs apps/halokey/src/main.rs
git commit -m "feat(app): updater config, signing public key and the update state logic"
```

---

### Task 4: Background check, notification, tray item, download and install, and commands

**Files:**
- Modify: `apps/halokey/src/update.rs`, `apps/halokey/src/main.rs` (`spawn_service`, `UiEvent::ShowUpdates`, the tray `install-update` menu event, `manage(Updates)`, `update::spawn_loop` in `setup`, register commands)
- Test: `cargo test` (the pure logic was covered in Task 3); this task is judged by the build, clippy and the end-to-end run in Task 9

**Interfaces:**
- Consumes: `refresh_tray_menu`, `update_notification` and `UpdateSettings` from Task 1; all functions from Task 3.
- Produces:
  - `pub struct Updates { state: Mutex<UpdateState>, pending: tauri::async_runtime::Mutex<Option<tauri_plugin_updater::Update>> }` (`.manage(Updates::default())` in `main`; the initial state is decided by `unsupported_reason(bundle_type(), current_exe)`).
  - `pub fn set_state(app: &AppHandle, state: UpdateState)`: store the state, `app.emit("halokey-update", &state)`, call `refresh_tray_menu(app, Some(&version))` for `Available`, otherwise `refresh_tray_menu(app, None)`.
  - `pub async fn check(app: &AppHandle, manual: bool) -> UpdateState`; `pub async fn install(app: &AppHandle) -> Result<(), String>`; `pub fn spawn_loop(app: AppHandle)`.
  - Commands: `update_status() -> UpdateState`, `check_update() -> UpdateState`, `install_update() -> Result<(), String>`, `open_release_notes(version: String) -> Result<(), String>`.
  - `main.rs`: `fn spawn_service(app: &AppHandle) -> Service` (extracted from `setup`: builds `Config` from the current keymap file and settings); `UiEvent::ShowUpdates` (`{"kind":"showUpdates"}`).

- [ ] **Step 1: Extract `spawn_service` and make `setup` call it**

Run: `cargo test -p halokey-app --locked`
Expected: all existing tests PASS (pure refactoring).

- [ ] **Step 2: Implement `check`**

When unsupported, return the current `Unsupported` state directly without any network request. `Checking` → `app.updater()?.check()`: `Some(update)` is stored in `pending` and the state becomes `Available`; if `should_notify` is true, set the state first (tray item, event), then send the notification (this fails when the system has no notification service: ignore the result and only `eprintln!`; the tray item and the settings page hint are unaffected), then write `notifiedVersion` back to the settings file; `None` → `UpToDate`; error → `after_check_error(manual, …)`, together with `eprintln!`.

- [ ] **Step 3: Implement `install`**

Return `Err` when `can_install` is false. `download(progress callback → Downloading{…})` → state `Installing` → take out the device service and `stop()` it → `update.install(bytes)` → on success `app.restart()`; on failure `state_after_install_error`, put a new `spawn_service` back into `App.service`, and return `Err`.

- [ ] **Step 4: Implement `spawn_loop`, the commands and the tray item**

Loop: first sleep `FIRST_CHECK_DELAY`, then read the settings in each round: call `check(app, false)` only if `autoCheck` is true, then sleep `CHECK_INTERVAL`. Tray `install-update`: `show_main` + `app.emit("halokey", UiEvent::ShowUpdates)`. `open_release_notes` opens `release_notes_url(&version)` with the opener.

- [ ] **Step 5: Run the checks**

Run: `cargo test --workspace --locked && cargo clippy --workspace --all-targets --locked -- -D warnings && cargo fmt --all -- --check`
Expected: everything passes.

- [ ] **Step 6: Smoke test on this machine (needs jiangzhuo's consent)**

The running halokey-app holds the device, so the smoke test has to stop it first. Ask for consent in #halokey first; once given: `cd ui && npm run build`, `cargo build --release -p halokey-app`, `systemctl --user stop halokey-app`, run the new binary with `HALOKEY_SHOW_MAIN=1`, confirm that the "Updates" section of the settings page shows `Running from source; updates are not automatic` (source build), that the tray menu is in the interface language, and that the tray menu follows when the language is switched; then quit and start the app again the original way (`systemd-run --user --collect --unit=halokey-app <original binary>`). Without consent, skip this and state in the task report that it was not done.

- [ ] **Step 7: Commit**

```bash
git add apps/halokey/src/update.rs apps/halokey/src/main.rs
git commit -m "feat(app): check for updates on start and every 6 h, notify once, install on confirmation"
```

---

### Task 5: "Updates" section of the settings page

**Files:**
- Create: `ui/src/components/UpdateCard.svelte`, `ui/src/components/__tests__/update-card.test.svelte.ts`
- Modify: `ui/src/lib/tauri.ts`, `ui/src/pages/Settings.svelte`, `ui/src/App.svelte`, `ui/src/lib/i18n.ts`

**Interfaces:**
- Consumes: the commands and the `halokey-update` event from Task 4, `UiEvent` `showUpdates`.
- Produces (`tauri.ts`): the `UpdateState` type (one-to-one with the JSON in Task 3); `api.updateStatus(): Promise<UpdateState>`, `api.checkUpdate(): Promise<UpdateState>`, `api.installUpdate(): Promise<void>`, `api.openReleaseNotes(version: string): Promise<void>`; `subscribeUpdate(handler: (s: UpdateState) => void): Promise<() => void>`; for tests, `setMockUpdate(s: UpdateState)` (`resetMocks` resets it to `{ state: "idle" }`); `UiEvent` gains `{ kind: "showUpdates" }`.

- [ ] **Step 1: Write the failing tests**

```ts
it("shows the version and installs on click", async () => {
  setMockUpdate({ state: "available", version: "0.2.0" });
  const install = vi.spyOn(api, "installUpdate");
  render(UpdateCard);
  await tick();
  expect(screen.getByText(/0\.2\.0/)).toBeTruthy();
  await fireEvent.click(screen.getByRole("button", { name: "Download and install" }));
  expect(install).toHaveBeenCalledOnce();
});
it("disables install while downloading and shows progress", async () => {
  setMockUpdate({ state: "downloading", downloaded: 1048576, total: 4194304 });
  render(UpdateCard); await tick();
  expect(screen.queryByRole("button", { name: "Download and install" })).toBeNull();
  expect(screen.getByText(/1\.0 \/ 4\.0 MB/)).toBeTruthy();
});
it("explains source runs and cancelled authorization", async () => {
  setMockUpdate({ state: "unsupported", reason: "fromSource" });
  render(UpdateCard); await tick();
  expect(screen.getByText("Running from source; updates are not automatic")).toBeTruthy();
});
it("auto-check toggle writes settings", async () => {
  const spy = vi.spyOn(api, "setSettings");
  render(UpdateCard); await tick();
  await fireEvent.click(screen.getByRole("checkbox", { name: "Check for updates automatically" }));
  expect(spy).toHaveBeenCalledWith({ updates: { autoCheck: false } });
});
it("release notes link opens the release page", async () => {
  setMockUpdate({ state: "available", version: "0.2.0" });
  const open = vi.spyOn(api, "openReleaseNotes");
  render(UpdateCard); await tick();
  await fireEvent.click(screen.getByRole("button", { name: "Release notes" }));
  expect(open).toHaveBeenCalledWith("0.2.0");
});
it("progress without a total shows only the downloaded size", async () => {
  setMockUpdate({ state: "downloading", downloaded: 2097152, total: null });
  render(UpdateCard); await tick();
  expect(screen.getByText(/2\.0 MB/)).toBeTruthy();
  expect(document.body.textContent).not.toContain("NaN");
});
```

(The `cancelled` state shows `"Authorization cancelled; you can try again later"`; `error` shows `message` verbatim; `upToDate` shows `"You're up to date"`; `checking` shows `"Checking…"`; `installing` shows `"Installing…"`. Add one rendering assertion for each in the same file.)

- [ ] **Step 2: Run and confirm they fail**

Run: `cd ui && npx vitest run src/components/__tests__/update-card.test.svelte.ts`
Expected: FAIL (the component does not exist).

- [ ] **Step 3: Implement**

`UpdateCard.svelte`: current version (`api.snapshot().version`), automatic check switch (`getSettings().updates.autoCheck`), "Check for updates" button (disabled in `checking` / `downloading` / `installing`), status line, and in `available` a "Release notes" button and a "Download and install" button; on mount, `updateStatus()` + `subscribeUpdate`. Byte counts are shown in MB with one decimal. `Settings.svelte` places `<section class="card" id="updates"><UpdateCard /></section>` after the "General" card. `App.svelte`: on `showUpdates` → `page = "settings"`, and after `tick()`, `document.getElementById("updates")?.scrollIntoView()`. New strings go into the EN and JA tables of `i18n.ts` (Chinese as the key: `更新`, `当前版本`, `自动检查更新`, `检查更新`, `正在检查…`, `已是最新版本`, `有新版本`, `发布说明`, `下载并安装`, `正在下载`, `正在安装…`, `已取消授权，可以稍后再试`, `从源码运行，不自动更新`, `这种安装方式不支持自动更新`).

- [ ] **Step 4: Run and confirm they pass**

Run: `cd ui && npm test && npm run check && npm run build`
Expected: all PASS (including the key set and template literal checks in `i18n.test.ts`), 0 errors.

- [ ] **Step 5: Commit**

```bash
git add ui/src/components/UpdateCard.svelte ui/src/components/__tests__/update-card.test.svelte.ts ui/src/lib/tauri.ts ui/src/pages/Settings.svelte ui/src/App.svelte ui/src/lib/i18n.ts
git commit -m "feat(ui): Updates section in Settings with progress, release notes and auto-check"
```

---

### Task 6: `tools/make_latest_json.py`

**Files:**
- Create: `tools/make_latest_json.py`, `tools/tests/test_make_latest_json.py`
- Modify: `.github/workflows/docs.yml` (add a step `python3 -m unittest discover -s tools/tests -v`)

**Interfaces:**
- Produces:
  - `PLATFORMS: dict[str, str]` (key → file name regex): `linux-x86_64-deb: r"_amd64\.deb$"`, `linux-aarch64-deb: r"_arm64\.deb$"`, `darwin-aarch64-app: r"_aarch64\.app\.tar\.gz$"`, `darwin-x86_64-app: r"_x64\.app\.tar\.gz$"`, `windows-x86_64-nsis: r"_x64-setup\.exe$"`, `windows-x86_64-msi: r"_x64_en-US\.msi$"`.
  - `check_version(requested: str, conf_version: str, cargo_version: str) -> str` (strips the leading `v`; raises `ValueError` if the three differ).
  - `build_manifest(version: str, artifacts: Path) -> dict` (exactly one matching file per platform, with a `.sig` of the same name, otherwise `ValueError` listing the missing keys; `url` = `https://github.com/jiangzhuo/halokey/releases/download/v{version}/{name}`; `signature` = the `.sig` text as is).
  - CLI: `python3 tools/make_latest_json.py --artifacts DIR --out FILE (--tag vX.Y.Z | --version-from-conf)`; reads the versions from `apps/halokey/tauri.conf.json` and the root `Cargo.toml`; on failure, exits with code 1 and prints the reason.

- [ ] **Step 1: Write the failing tests**

```python
class MakeLatestJson(unittest.TestCase):
    def test_full_manifest(self):
        d = fake_artifacts("0.2.0")  # six packages + .sig, signature content is "SIG-<file name>"
        m = build_manifest("0.2.0", d)
        self.assertEqual(m["version"], "0.2.0")
        self.assertNotIn("notes", m)
        self.assertEqual(set(m["platforms"]), set(PLATFORMS))
        self.assertNotIn("linux-x86_64", m["platforms"])
        deb = m["platforms"]["linux-aarch64-deb"]
        self.assertEqual(deb["url"], "https://github.com/jiangzhuo/halokey/releases/download/v0.2.0/halokey_0.2.0_arm64.deb")
        self.assertEqual(deb["signature"], "SIG-halokey_0.2.0_arm64.deb")
    def test_missing_platform_fails(self):
        d = fake_artifacts("0.2.0", skip="halokey_0.2.0_arm64.deb")
        with self.assertRaisesRegex(ValueError, "linux-aarch64-deb"):
            build_manifest("0.2.0", d)
    def test_missing_signature_fails(self):
        d = fake_artifacts("0.2.0", skip_sig="halokey_0.2.0_x64-setup.exe")
        with self.assertRaisesRegex(ValueError, "windows-x86_64-nsis"):
            build_manifest("0.2.0", d)
    def test_version_must_match_everywhere(self):
        self.assertEqual(check_version("v0.2.0", "0.2.0", "0.2.0"), "0.2.0")
        with self.assertRaises(ValueError):
            check_version("v0.2.1", "0.2.0", "0.2.0")
```

- [ ] **Step 2: Run and confirm they fail**

Run: `python3 -m unittest discover -s tools/tests -v`
Expected: ImportError (the module does not exist).

- [ ] **Step 3: Implement** (standard library only: `argparse`, `json`, `re`, `tomllib`, `pathlib`)

- [ ] **Step 4: Run and confirm they pass**

Run: `python3 -m unittest discover -s tools/tests -v && python3 tools/check_docs.py`
Expected: all OK.

- [ ] **Step 5: Commit**

```bash
git add tools/make_latest_json.py tools/tests/test_make_latest_json.py .github/workflows/docs.yml
git commit -m "build: generate latest.json from signed release artifacts"
```

---

### Task 7: Release process

**Files:**
- Modify: `.github/workflows/release.yml`

**Interfaces:**
- Consumes: the CLI from Task 6; the secrets `TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`.
- Produces: each build job uploads the workflow artifact `halokey-<name>` (installers, update packages, `.sig`); the `publish` job.

- [ ] **Step 1: Change the `bundle` matrix**

| name | os | args |
|---|---|---|
| `linux-x86_64` | `ubuntu-22.04` | `--bundles deb` |
| `linux-aarch64` | `ubuntu-22.04-arm` | `--bundles deb` |
| `macos-arm64` | `macos-latest` | `--target aarch64-apple-darwin --bundles app,dmg` |
| `macos-x86_64` | `macos-latest` | `--target x86_64-apple-darwin --bundles app,dmg` |
| `windows-x86_64` | `windows-latest` | `--bundles msi,nsis` |

The build command becomes `cargo tauri build ${{ matrix.args }}` (without `--no-sign`), with the two secrets in `env`. Collect `*.deb`, `*.dmg`, `*.msi`, `*-setup.exe` and their `.sig`; the macOS `halokey.app.tar.gz(.sig)` is renamed to `halokey_<version>_<aarch64|x64>.app.tar.gz(.sig)` (version read from `tauri.conf.json`). AppImage is no longer collected.

- [ ] **Step 2: Add the `publish` job**

`needs: bundle`, `runs-on: ubuntu-latest`, `permissions: contents: write`. `actions/download-artifact@v4` (`merge-multiple: true`) into `dist/`; when triggered by a tag, `python3 tools/make_latest_json.py --artifacts dist --out dist/latest.json --tag ${{ github.ref_name }}`, then `softprops/action-gh-release@v2` (`draft: true`, `files: dist/*`); on `workflow_dispatch`, use `--version-from-conf` and only upload `dist/latest.json` as a workflow artifact. Reduce the workflow's top-level `permissions` to `contents: read`.

- [ ] **Step 3: Validate locally**

Run: `python3 -c "import yaml,sys; yaml.safe_load(open('.github/workflows/release.yml'))" && echo OK`
Expected: `OK`. Then run the CLI once on the fake artifact directory from the Task 6 tests: `python3 tools/make_latest_json.py --artifacts <fake directory> --out /tmp/latest.json --version-from-conf`, Expected: exit code 0, six platform keys.

- [ ] **Step 4: Commit**

```bash
git add .github/workflows/release.yml
git commit -m "ci(release): signed deb/app/nsis/msi updater bundles, arm64 deb, latest.json, no AppImage"
```

---

### Task 8: Documentation

**Files:**
- Modify: `README.md`, `README.zh.md`, `docs/01-architecture.md`, `docs/01-architecture.zh.md`, `AGENTS.md`

- [ ] **Step 1: Both README versions**

In the feature table, change "auto-update planned" to done and describe how it works (notify → confirm → install); change the installation section to: on Linux use the deb from the Release (x86_64 / arm64), and no longer mention AppImage; add a "Releasing" subsection: change the version in `apps/halokey/tauri.conf.json` and the root `Cargo.toml` → commit → push a `vX.Y.Z` tag → check the draft on GitHub and publish it (users receive the update only after it is published); add `--no-sign` to a local `cargo tauri build` without the private key.

- [ ] **Step 2: Both architecture document versions**

In §7, milestone 5, state the scope of the completed automatic updates (deb, macOS .app, Windows NSIS / MSI; no updates when running from source) and the date.

- [ ] **Step 3: AGENTS.md §3**

Add a sentence: with `createUpdaterArtifacts` enabled, a local `cargo tauri build` needs `TAURI_SIGNING_PRIVATE_KEY`, otherwise add `--no-sign`.

- [ ] **Step 4: Validate and commit**

Run: `python3 tools/check_docs.py`
Expected: `✅ All checks passed`.

```bash
git add README.md README.zh.md docs/01-architecture.md docs/01-architecture.zh.md AGENTS.md
git commit -m "docs: auto-update, deb-only Linux releases and the release steps"
```

---

### Task 9: Store the secrets, rehearse and test end to end (confirm separately before every outward-facing step)

- [ ] **Step 1: Push the branch and open a PR** — first ask jiangzhuo in #halokey (target: `jiangzhuo/halokey`, branch `feat/auto-update` → `main`).
- [ ] **Step 2: Write the repository secrets** — ask jiangzhuo first; after confirmation, `gh secret set TAURI_SIGNING_PRIVATE_KEY -R jiangzhuo/halokey < ~/.tauri/halokey-updater.key` and `gh secret set TAURI_SIGNING_PRIVATE_KEY_PASSWORD -R jiangzhuo/halokey < ~/.tauri/halokey-updater.key.password`. Expected: `gh secret list -R jiangzhuo/halokey` lists both.
- [ ] **Step 3: Rehearse** — on the PR branch, `gh workflow run release.yml -R jiangzhuo/halokey --ref feat/auto-update`. Expected: the five build jobs and `publish` all succeed; download the `latest.json` artifact: all six platform keys are present and the signatures are non-empty; macOS / Windows also package successfully without certificates.
- [ ] **Step 4: End to end** — jiangzhuo decides when: after merging, release v0.1.0 (the first version with the update feature) and publish it, and install its deb on LittleBlack; then release v0.1.1 and publish it; confirm that the notification, authorization, installation and restart all work, and that the device keys work after the restart.
