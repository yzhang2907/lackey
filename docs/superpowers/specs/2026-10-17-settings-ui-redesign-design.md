# halokey settings UI redesign · Design document

> 2026-10-17 · Confirmed with jiangzhuo section by section (wireframes in `.superpowers/brainstorm/31689-1792191710/content/`).
> This document is the basis for the implementation plans; an internal working document, in English only.

## 1. Goals and scope

**Goal**: Replace the current debug panel with a desktop settings interface as complete as olanzi (a native macOS app) and with VIA-style interaction, and add the three things unique to halokey: per-layer backlight, halo menus and pointer movement.

**Success criteria**

- Users can complete all configuration without looking at JSON: keymap (four layers × three gestures), combo recording, APPs, macros, halos, pointer movement, per-layer backlight, device settings.
- The visuals and information architecture match olanzi's screenshots (dark, device in the center, gesture cards, categorized keycode palette, discard / save at the bottom).
- The halo wheel is a Surface Dial style segmented ring that appears around the mouse pointer.
- Everything is verified on hardware on this Linux (GNOME / X11) machine.

**Non-goals (not in this effort)**

- Multiple presets and automatic switching per application (decided: a single configuration).
- Firmware OTA (would require reproducing Studio's update protocol).
- Hardware verification on Wayland, macOS and Windows.
- Plugin marketplace, cloud services.

## 2. Tech stack

- Frontend: **Svelte 5 + Vite + TypeScript**, no UI framework dependency; styles use CSS variables, dark by default, with the light theme as a variable replacement.
- Two entry pages: `index.html` (main window) and `halo.html` (wheel overlay window), built by Vite's multi-page build into `ui/dist`.
- Tauri 2 configuration: `build.beforeBuildCommand = "npm run build"`, `beforeDevCommand = "npm run dev"`, `devUrl = http://localhost:5173`, `frontendDist = ../../ui/dist`. CI runs `npm ci && npm run build` before cargo.
- Types: `ui/src/model/keymap.ts` has hand-written types such as `HostKeymap`, corresponding one-to-one to Rust's JSON shape; vitest runs round-trip tests on the example JSON.
- The backend does not change: the command / snapshot / event interface of `crates/runtime` is extended on this basis (see §8).

## 3. Information architecture

```
Top bar: ☰ HALOKEY | Keymap · Settings | always on the right: ● Connected · 🔋 60% · Firmware 4.4.2
Keymap page
  Layer bar: Layer [0][1][2][3]        This layer's backlight: ●Key 1 breathe ●Key 2 solid ○Key 3 off ●Knob solid · Brightness 14 · Edit…
  Stage: left column (knob press card, turn left label) · device render (light rings follow the backlight) · right column (turn right label, key 1/2/3 cards)
  Keycode palette: categories on the left | breadcrumb "Top key › Press" · output mode [Hold][Tap once][Burst ×N] | keycode grid / cards
  Bottom bar: Discard changes · Save locally
  Full-page editors (entered from the palette, back arrow): macro editor, halo editor, APP editor, combo recording
Settings page (top right: interface language)
  Vibe Key | Lighting · Microphone | Power · Halo wheel | Keymap file | General
Wheel overlay window (separate window, not focusable)
```

Minimum window size 960×640; default 1100×760.

## 4. Keymap page

### 4.1 Layer bar

- Four layer buttons of equal width and height, with the current layer highlighted; if a gesture on a non-base layer is inherited transparently, the card shows ▽.
- **Backlight strip for this layer** (new): each of the four lights has a status dot (off = gray, solid = warm color, breathe = blinking animation) + name + mode text, with "Brightness N" and "Edit…" on the right.
  - Clicking "Edit…" expands below the strip: one row per light with [Off][Solid][Breathe] segments + a brightness slider 0–20; at the far right a "Follow Layer 0" switch (Layer 0 itself does not have this switch).
  - Turning off "Follow Layer 0" creates a backlight record for this layer; turning it on deletes the record.
- The light rings on the device render reflect the backlight of the layer being edited in real time (breathe uses a CSS animation).

### 4.2 Device render

- Hand-drawn SVG (no third-party assets): light-colored body, microphone grille at the top, large knob, three round keys, and a colorable light ring around each key.
- "Turn left / Turn right" labels on both sides of the knob show the current action; clicking one selects that gesture.
- Clicking a key / the knob on the device = selecting that control's single press gesture (equivalent to clicking the card).

### 4.3 Gesture cards

- One card each for key 1 / 2 / 3 / knob press, with three columns: press · double press · long press; each column shows the short action name (`Fn`, `Switch to Chrome`, `Halo "Main menu"`, `Pointer ↓40`), ⊠ for disabled and ▽ for transparent inheritance.
- The selected column is highlighted; the breadcrumb of the keycode palette changes with it to "control › gesture".
- Rotation gestures have only a single press, so the card has only one column.

### 4.4 Keycode palette

Categories (left column, fixed order): Common · Letters · F keys · Keypad · Mouse | Combo · Layer · APP · Macro · Halo · Pointer.

- Keycap categories (Common / Letters / F keys / Keypad / Mouse): a grid of keycaps, click to assign; the first cells always hold two special keycaps: ▽ transparent inheritance (non-base layers) and ⊠ no action / disable gesture. The Mouse category contains left / right / middle / button 4 / button 5 / wheel ↑ / wheel ↓.
- Combo: a recorder (captures real keyboard input, at most 4 modifiers + 1 main key) + "Assign combo"; modifiers can also be checked by hand + a main key selected.
- Layer: ▽, ⊠, MO(1), MO(2), MO(3); available only for the single / long press of keys and the knob press.
- APP: cards A0 A1 A2… (name + WM_CLASS); "Add app" opens the APP editor (name, WM_CLASS, executable path, pick from the list of currently open windows).
- Macro: cards M0 M1…; "New macro" opens the macro editor (same as olanzi: three kinds of steps, APP / wait / combo, move up and down, delete, recording mode).
- Halo: cards H0 H1…; "New halo" opens the halo editor (§5).
- Pointer: four direction keycaps ↑↓←→ + a step input (pixels, default 20), combined into `pointerMove`.
- Output mode segments: Hold / Tap once / Burst (with a − N + stepper, 2–20); the rules are the same as olanzi's (rotation and double press cannot hold).

### 4.5 Save and discard

- All changes go into the in-memory draft first; "Save locally" in the bottom bar validates (calling Rust's `validate`), then writes the file and sends `SetKeymap`; "Discard changes" goes back to the last save.
- When there are unsaved changes, a small dot appears next to the tab in the top bar; closing the window does not lose the draft (the window is only hidden).

## 5. Halo menu

### 5.1 Editor

Opens as a full page (back arrow + title + name input).

- Left: ring preview with 8 wedge slots (SVG); slots with an action show the name + short action name, empty slots show ＋; clicking a wedge selects the slot.
- Right: slot list 1–8: name input, short action name, move up / move down / delete.
- Below: the reused keycode palette (without the Layer category) chooses the action for the selected slot; the action can be another halo.
- Bottom bar: Cancel · Save halo. Empty slots are not written to the config (options in the config contains only valid items, in slot order).

### 5.2 Wheel overlay window

- Segmented ring: outer diameter set by "Size" (small / medium / large = 280 / 360 / 440 px), inner diameter about 60%, N equal wedges arranged clockwise starting from 12 o'clock; the highlighted wedge is filled with the accent color, the others are translucent dark; the center circle shows the name of the highlighted item; a hint line at the bottom says "Turn the knob to choose · press to confirm · any key to cancel".
- Position: around the mouse pointer (default) or screen center; timeout 4 seconds (configurable).
- Behavior does not change: turn to choose, press to confirm, any key to cancel, close on timeout; the runtime pushes the events.
- Window: transparent, borderless, always on top, not in the taskbar, not focusable; under Wayland it degrades to an ordinary window that stays visible when always-on-top fails (recorded as a known limitation).

## 6. Settings page

Seven cards; every change is written to the device immediately and verified by reading back, and failures show red text on the right of the row; there is no save button.

| Card | Content |
|---|---|
| Vibe Key | Status row (connection · key unit online · battery level · voltage · heartbeat / echo counts); firmware (key unit / receiver); hand back control when idle (never / 1 / 5 / 10 / 15 / 30 / 60 minutes); the device's own keymap (write to device, read from device); connection help (collapsed: udev rules, replugging, waking from standby); buttons: refresh status, disconnect |
| Lighting | Lighting mode [Off][All on][Work]; all-on brightness slider 0–20; hint "Per-light effects are set per layer on the Keymap page" |
| Microphone | Capture switch; hardware noise reduction [Off][On]; set as the system default input (Linux: PipeWire / PulseAudio) |
| Power | Sleep / auto power-off [Off][1][2][3][4 hours]; standby delay (seconds, dropdown) |
| Halo wheel | Position [Around the pointer][Screen center]; auto close (2 / 4 / 6 / 10 seconds); size [Small][Medium][Large] |
| Keymap file | Summary of the current file; Import… / Export… (file dialogs); load default keymap; import from device keys |
| General | Launch at login; on window close [Stay in tray][Quit]; theme [Follow system][Dark][Light]; about + open log |

The interface language dropdown is at the top right of the page (Simplified Chinese / English) and is saved in `settings.json`. The serial number is not shown.

## 7. Data model changes (config version 6)

```jsonc
// keymap.json
{
  "version": 6,
  "lighting": { "lights": [ { "mode": "breathe", "brightness": 14 }, … ×4 ] },   // Layer 0 backlight (optional = leave the lights alone)
  "layers": [ { "id": 1, "controls": [ … ], "lighting": { "lights": [ … ] } } ],   // optional = follow Layer 0
  "halos": [ … ]   // unchanged
}
// settings.json (app preferences, not part of the keymap file)
{ "idleMinutes": 5, "language": "zh", "theme": "system", "closeToTray": true,
  "halo": { "position": "pointer", "timeoutSeconds": 4, "size": "medium" } }
```

- `LightEffect { mode: off|solid|breathe, brightness: 0–20 }` maps to the device record: `kind` = 0/1/2, `brightness` is written to both `always_on_brightness` and `breathe_brightness`; `work_time` and `breathe_level` keep the device's current values.
- Rust side: `HostKeymap.lighting: Option<LayerLighting>` and `HostLayer.lighting: Option<LayerLighting>` take part in `required_version` (6 if present).
- Runtime: when the set of active layers changes, take the highest-numbered active layer that has a backlight, otherwise Layer 0; compare with the last effective backlight written and write to the device only if it differs; writes go through a 100 ms debounce and use the existing minimal-difference sequence of `set_lighting`. When no layer has a backlight, do not touch the lights.
- The lighting mode / all-on brightness are not in the keymap file; the settings page writes them to the device directly.
- Added from phase 2 measurements (2026-10-18): in work mode a light effect shows for only `work_time` seconds, so the runtime writes 255 as the `work_time` of lit lights; global modes 0 / 1 both ignore the per-light settings, so whenever a layer has a backlight record the runtime writes the global mode as 2 (work). **To be decided in phase 5**: when the keymap file has a backlight, the "Lighting mode" on the settings page is overwritten by the runtime at the next layer switch — the settings page should show it as read-only with the hint "Owned by layer backlight", or make it writable only when there is no backlight record at all. After the settings page writes the lights directly, the runtime already invalidates its own cache, and the next layer switch rewrites them.

## 8. Frontend/backend interface

Tauri commands (additions and removals on top of the existing ones):

| Command | Description |
|---|---|
| `snapshot` | Adds `paused / standby / link / activeLayers / effectiveLighting` |
| `get_keymap` / `save_keymap` | Unchanged; `save_keymap` validates first, then writes the file, then sends it |
| `validate_keymap(json)` | New: validates without saving, so that the frontend can show errors in real time |
| `read_device_keys` / `write_device_keys` | Unchanged |
| `device_info` / `power_info` / `set_lighting_mode(mode, brightness)` / `set_sleep_delay` / `set_standby_delay` / `set_mic_enabled` / `set_noise_reduction` | Lighting is split into one global command (mode + brightness); the four lights are written per layer by the runtime |
| `get_settings` / `set_settings(partial)` | Replaces `get_autostart / set_autostart / set_idle_minutes`; writes `settings.json` in one go and takes effect immediately |
| `list_windows` | New: returns the WM_CLASS and title of the current X11 top-level windows, for the APP editor to pick from |
| `set_default_audio_input` | New: Linux uses `pactl set-default-source` |
| `open_log_dir` / `import_keymap(path)` / `export_keymap(path)` | New; file dialogs use `tauri-plugin-dialog` |

Event `halokey` (existing + new): `connected / disconnected / key / battery / error / paused / resumed / haloShow / haloSelect / haloHide / layers { active: [1] }`.

## 9. Error handling

- Device write failure: red text in the row + event log; no popup.
- Validation failure on save: the bottom bar shows the error returned by Rust in red, and the card / slot with the error is highlighted (the error carries an `index` / `halo` field).
- Receiver disconnected: the status in the top bar turns gray, the keymap page can still be edited, and buttons that write to the device are disabled.
- Wheel window creation failure (Wayland etc.): the halo action degrades to "log only", and the settings page shows a one-time hint.

## 10. Tests

- Rust: per-layer backlight resolution (set of active layers → effective backlight), round trip of the version 6 fields, debounced runtime writes (with a fake clock).
- TypeScript (vitest): the keymap editing reducer (assign, clear, transparent inheritance, combo recording results), the keycode table, example JSON round trip, completeness of the i18n tables.
- Hardware checklist (this machine): lights change when switching between the four layers; the halo's segmented ring appears / chooses / confirms / cancels / times out; combo recording; switching to an APP after picking it from the window list; macros; pointer; write and read-back of every item on the settings page; import and export; light theme; English interface.

## 11. Migration and cleanup

- Delete the old implementation `ui/*.js`, `ui/*.html`, `ui/*.css`; keep `docs/examples/*.json` and upgrade them to examples with `lighting`.
- Add the `lighting` field to `docs/03-config-format`; replace the README screenshots with the new interface (one each in Chinese and English).
- `tools/check_docs.py` skips `docs/superpowers/` (internal working documents, in one language only).

## 12. Phases

1. Frontend skeleton + keymap page (Layer bar, device image, gesture cards, keycode palette, save / discard) + settings page read-only display.
2. Per-layer backlight (model, runtime, UI).
3. Halo editor + segmented ring wheel.
4. Combo recording, APP editor (with window list), macro editor.
5. All writable items on the settings page, import and export, themes, English, system microphone.
6. Clean up the old UI, documentation and screenshots, repackage the `.deb`.

After each phase, verify on hardware on this machine before moving on to the next.
