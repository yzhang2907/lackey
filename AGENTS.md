# AGENTS.md · Project memory

> Lackey is a fork of [HaloKey](https://github.com/jiangzhuo/halokey) by jiangzhuo. Keep the `LICENSE` file, `THIRD_PARTY_NOTICES.md` and the credit in the README. The files in `docs/superpowers/` and `docs/evidence/` are from HaloKey and keep the old name.

> Project-level memory, loaded automatically at the start of every session. Read this before changing any convention.

---

## 1. Language conventions

| Context | Language |
|---|---|
| Chat with the user | **English** by default |
| Code comments, test names and messages, logs, `lackey-cli` output, tool and script output | English |
| Internal plans and specs (`docs/superpowers/`), this file | English |
| Commit messages | English (the repository is public) |
| Documentation (`README`, `docs/`) | **English and Chinese (mandatory)**, see §2 |
| Text visible in the UI | **English, Chinese and Japanese**: `t()` in the frontend, `lackey_i18n::tr!()` in the backend; translations in `locales/` |

- Chinese appears only in the localization, nowhere else in the repository: `*.zh.md` files, `locales/zh.json`, and the language names and separators in `ui/src/lib/i18n.ts`. Language-switch links such as `[中文](README.zh.md)` are part of it, and a test may quote a localized string only to check the localization itself.
- The English text is the lookup key and is written in the code. `locales/zh.json` and `locales/ja.json` hold the translations for the frontend and the backend; a new string needs an entry in both files, and a changed English string needs its key changed in both.
- Frontend: `t("Save")`. When one English word needs different translations, add a context that is never shown: `t("Press|light")`.
- Backend: any text that can reach the UI (errors, status, prompts) is written as `lackey_i18n::tr!("Could not read {path}: {e}")`, which takes the translations from the locale files at compile time, so a missing one does not build; the test `crates/i18n/tests/no_chinese_only_text.rs` fails on Chinese anywhere in the Rust sources, comments and logs included. Terminal logs and `lackey-cli` output do not need `tr!`; write them in plain English.

## 2. Bilingual documentation rules

- English is the default entry point and its file names carry no language suffix; the Chinese version adds `.zh.md` and sits next to it in the same directory.
- A new document must be created in both versions; a change to one must be made in the other.
- The two versions have the same Markdown structure: heading levels, table shapes, number of code blocks.
- Every document in `docs/` has a `📚` docs-set navigation line and a `🌐` language link at the top.
- Never translate hex, byte sequences, commands, paths, symbol names, error codes or the `[CONFIRMED]` / `[INFERRED]` tags.
- The root README also has a Japanese version, `README.ja.md` (only the README has one): change all three READMEs together; `check_docs.py` checks it too.
- These rules do not apply to this file or to `docs/superpowers/`, which exist in English only.
- After any change, run `python3 tools/check_docs.py`; the work is not done until it passes.

## 3. Tech stack

Rust workspace + Tauri 2. The frontend is in `ui/`: Svelte 5 + Vite + TypeScript (`npm test` / `npm run check` / `npm run format` / `npm run lint:css`, which CI checks). The debug build `cargo run -p lackey-app --no-default-features` loads the Vite dev server at `http://localhost:5177` (run `npm run dev` first). `cargo build --release -p lackey-app` (default feature `custom-protocol`) and `cargo tauri build` embed `ui/dist`; the latter runs `npm run build` itself, the former needs a manual `npm run build` first. **Every cargo command (including `cargo test` / `cargo clippy`) requires `ui/dist` to exist**, otherwise `build.rs` stops with an error that says so. For the crate layout and data flow see `docs/01-architecture.md`.
In-app updates are off: `UPDATES_ENABLED` in `apps/lackey/src/update.rs` and `bundle.createUpdaterArtifacts` in `tauri.conf.json` are both false. `docs/04-releasing.md` says what is needed to turn them on.
Styling: spacing, font sizes, radii, heights and colours come from the variables in `ui/src/app.css`, which defines every colour for the dark and the light theme; `lint:css` rejects literal values, and `contrast.test.ts` checks both themes. Buttons are `button` plus `primary` / `ghost` / `danger` / `small` / `square`, or `bare` for a clickable area that draws itself. Check a visual change in both themes. Icons are Phosphor Icons in the bold weight, listed in `ui/src/lib/icons.ts` and drawn by `Icon.svelte`; do not use Unicode symbols as icons.
Platform-specific code is allowed only in the platform modules of `crates/input`, `crates/wm` and `crates/hid`, and in `apps/lackey`.

## 4. Protocol invariants (use them as they are, do not derive them again)

- Device AU05, VID `0xFFF1` / PID `0x00DD`. Interface 2 = standard HID (Consumer `0x01` / Mouse `0x02` / Keyboard `0x03`), interface 3 = vendor channel (usage page `0xFFFC`, report ID `0x55`).
- TEA / ECB / 8-byte blocks / 32 rounds, delta `0x9E3779B9`, decryption sum starts at `0xC6EF3720`, key `ca ba a5 ca 6d 8a 2a bc ba 9e 5a ca ca 8b b8 9b`, self-check `TEA_Enc(00×8) == 38 90 c4 99 a3 60 aa ad`.
- The plaintext is 64 bytes; on the wire it is the report ID + the first 63 bytes of ciphertext; for replies, decrypt only the first 7 blocks.
- Key table: read `01 06 50 01 <index>`, write `01 06 50 04 <index> 01 <num> <type> <code>`, write acknowledgement access `0x14`, read-back access `0x11`.
- Entry types: `0x02` keyboard, `0x03` system/multimedia, `0x07` mouse page (key code N = mouse button N+1, `0x05`/`0x06` = wheel up/down, **no pointer movement**).
- Control index: 0 key 1 (top), 1 key 2 (middle), 2 key 3 (bottom), 3 knob press, 4 turn right, 5 turn left.
- A knob turn = a 0–10 ms pulse, a human key press = 80–2000 ms, threshold 25 ms.
- Device-unique identifiers (deviceSn, flashId) are never published; write `<REDACTED>` in documents.
- The complete protocol record is in the olanzi repository, `docs/02-vibekey-protocol.md` and `docs/05-verification-log.md`.

## 5. Known pitfalls

| Constraint | Explanation |
|---|---|
| Do not use `IOHIDManagerOpen` on macOS | It is all or nothing; hidapi calls `IOHIDDeviceOpen` device by device. Verify before trusting it |
| Linux `/dev/hidraw*` defaults to `root:root 0600` | `chmod a+rw` during development, ship udev rules with releases; the same goes for `/dev/uinput` |
| Windows output reports must have the exact length | Pad to 64 bytes including the report ID |
| Look at the raw plaintext to tell whether the device is offline | Really offline: `06 03 0a 11 00`; a bug in the code: not a single line is printed |
| Input Monitoring / Accessibility permission failures must be reported loudly | Skipping silently turns into "I press it and nothing happens" |
| `pkill -f` kills the current shell if its command line contains the same string | Use `pgrep` for an exact match |
| Blank window with NVIDIA + WebKitGTK | Set `WEBKIT_DISABLE_DMABUF_RENDERER=1` (already built into the app) |
| `cargo build -p` does not rebuild other bins | Run `cargo build --workspace` before verifying CLI behavior, otherwise you are using an old binary |
| The product display name is Lackey, identifiers are always lowercase lackey | `productName` = Lackey (the macOS / Windows app name and the installer file names follow it); the bundle id, executables, crates, config directory and repository name stay lowercase. On Linux, `tauri.linux.conf.json` changes productName back to `lackey`, because the deb package name is generated from it and must be lowercase; the display name in the application menu comes from `packaging/linux/lackey.desktop`. The Windows MSI upgradeCode belongs to Lackey; do not change it, and do not reuse the one from HaloKey, or the installer would replace that app |

## 6. Safety rules

- Read commands (queries, reading the key table, reading the battery) may be sent at any time.
- Writing the key table is persistent but reversible; for experiments pick a slot where "it does not matter if it breaks" first, and read and keep the original value beforehand.
- Do not send other `access=0x04` write commands (brightness, microphone, lights, OTA) until their parameter format is known.
- A long press of the power key may power the device off; do not test it.

## 7. Evidence standard

- **[CONFIRMED]**: direct evidence (measured data, literals, device replies).
- **[INFERRED]**: indirect inference, still to be verified.
- Never write an inference as a conclusion; record failed attempts too.

## 8. Working with the user

- The user is willing to verify things by hand; when a hardware test is needed, say directly which control to press, in what order and how far apart.
- The user's observations on the spot take precedence over inference.
- Confirm every outward-facing action (opening a PR, filing an issue, commenting) separately, each time.
