# Settings UI redesign · Phase 1 implementation plan (frontend skeleton + keymap page + read-only settings page)

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Rebuild the frontend of the halokey desktop app with Svelte 5 + Vite + TypeScript, delivering an olanzi-style keymap page (Layer bar, device render, gesture cards, categorized keycode palette, discard / save) and a read-only settings page, replacing the existing vanilla JS debug panel.

**Architecture:** The frontend is a pure presentation layer: keymap editing happens in an in-memory draft (a pure-function reducer), and saving goes through Rust validation before the file is written and sent to the device thread; all device interaction still uses the existing commands / snapshots / events of `halokey-runtime`. Vite's multi-page build produces `index.html` (main window) and `halo.html` (wheel), and Tauri packs `ui/dist` into the binary.

**Tech Stack:** Svelte 5 (runes), Vite 8, TypeScript 5.9, vitest 5, @tauri-apps/api 2.12, Tauri 2.12, the existing crates of the Rust workspace.

**Spec:** `docs/superpowers/specs/2026-10-17-settings-ui-redesign-design.md` (this plan covers only phase 1 of its §12; phases 2–6 each get their own plan).

## Global Constraints

- Minimum window size 960×640, default 1100×760; dark is the default theme, and all colors go through `:root` CSS variables.
- Interface text uses Chinese as the source text, and English is looked up through `t()`; every new string must also be added to the English table.
- The config JSON shape is exactly the same as Rust `HostKeymap` (olanzi's `{"kind": {"_0": …}}` enum encoding); the frontend must not rewrite the version number, which is decided by Rust.
- The frontend never touches the device directly: reads and writes all go through Tauri commands; without a Tauri environment (`npm run dev` in a browser) it uses the mock in `lib/tauri.ts`.
- The serial number is not shown in the interface.
- At the end of every task: `npm test`, `npm run check`, `cargo clippy --workspace --all-targets -- -D warnings` and `cargo test --workspace` are all green before committing; commit messages are in English, ending with `Co-Authored-By: Claude Fable 5.1 <noreply@anthropic.com>`.
- Add no Rust dependencies; the frontend may use only the dependencies listed in §Task 1.

## Review Focus

1. **The config file contains an action kind the frontend does not know** (for example a future `shell`): the keymap page must still open, the gesture is shown as "Complex action", and saving preserves it as is without losing fields. → The round-trip test in Task 2 covers unknown actions.
2. **The draft and the device thread's keymap disagree** (after the device reconnects, `get_keymap` returns new content): it must not be silently overwritten while there are unsaved changes. → Task 4 reducer test: `loadSaved` does not overwrite when dirty.
3. **A rotation gesture is assigned something not allowed** (double press / long press / hold / MO): the palette must disable these options, and Rust validation on save is the last gate. → Task 4 and Task 8 tests.
4. **Clicking save while the receiver is disconnected**: the file is written as usual, `SetKeymap` queues in the thread and takes effect after reconnecting; the interface must not report "save failed". → Task 9 mock test and hardware check.
5. **Missing translations in the English interface**: all new strings go through `t()`. → The i18n completeness test in Task 6 scans the source for `t("…")` literals.

---

## File structure

```
ui/
  package.json  vite.config.ts  tsconfig.json  svelte.config.js  vitest.config.ts
  index.html  halo.html
  src/
    main.ts                 main window entry
    halo.ts                 wheel window entry (phase 1 keeps the current bubble implementation, phase 3 replaces it with the segmented ring)
    app.css                 theme variables and base styles
    App.svelte              top bar + page switching
    lib/tauri.ts            typed wrapper for Tauri commands / events + browser mock
    lib/i18n.ts             t() and the English table (migrated from the old i18n.js)
    model/keymap.ts         HostKeymap / HostAction / KeyEntry and other types and guards
    model/labels.ts         control names, key names, short action names
    model/codes.ts          categories and keycaps of the keycode palette
    model/draft.ts          keymap draft reducer (select, assign, output mode, discard)
    components/TopBar.svelte  LayerBar.svelte  DeviceView.svelte  GestureCard.svelte
               KnobLabel.svelte  Palette.svelte  KeyGrid.svelte  OutputModeSegment.svelte
               BottomBar.svelte  HaloBubbles.svelte
    pages/Keymap.svelte  pages/Settings.svelte
    model/__tests__/keymap.test.ts  labels.test.ts  codes.test.ts  draft.test.ts
    lib/__tests__/tauri.test.ts  i18n.test.ts
apps/halokey/tauri.conf.json         build hooks, devUrl, frontendDist, devCsp
apps/halokey/src/main.rs             new validate_keymap command; UiSnapshot gains activeLayers
crates/runtime/src/lib.rs            Snapshot gains active_layers, refreshed after apply()
.github/workflows/ci.yml             npm ci && npm run build before cargo
```

The old `ui/*.js`, `ui/*.css`, old `ui/index.html` and `ui/halo.html` are deleted in Task 11; Task 1 first keeps them out of the way of the Vite entries with the same names (`ui/index.html` would be overwritten, so Task 1 first backs them up to `ui/legacy/`).

---

### Task 1: Frontend project skeleton and Tauri wiring

**Files:**
- Create: `ui/package.json`, `ui/vite.config.ts`, `ui/tsconfig.json`, `ui/svelte.config.js`, `ui/vitest.config.ts`, `ui/src/main.ts`, `ui/src/halo.ts`, `ui/src/App.svelte`, `ui/src/app.css`, `ui/src/components/HaloBubbles.svelte`
- Move: `ui/index.html ui/halo.html ui/app.js ui/editor.js ui/halo.js ui/i18n.js ui/style.css ui/halo.css` → `ui/legacy/` (deleted in Task 11)
- Create: `ui/index.html`, `ui/halo.html` (Vite entries)
- Modify: `apps/halokey/tauri.conf.json`, `.gitignore`, `.github/workflows/ci.yml`

**Interfaces:**
- Produces: `npm run dev` (Vite 5173), `npm run build` (`ui/dist/index.html` + `ui/dist/halo.html`), `npm test`, `npm run check`; Tauri's `beforeDevCommand` / `beforeBuildCommand` point to them.

- [ ] **Step 1: Back up the old frontend**

```bash
cd ~/Desktop/halokey && mkdir -p ui/legacy && git mv ui/index.html ui/halo.html ui/app.js ui/editor.js ui/halo.js ui/i18n.js ui/style.css ui/halo.css ui/legacy/
```

- [ ] **Step 2: Write package.json and the tool configuration**

`ui/package.json`:

```json
{
  "name": "halokey-ui",
  "private": true,
  "version": "0.0.1",
  "type": "module",
  "scripts": {
    "dev": "vite",
    "build": "vite build",
    "preview": "vite preview",
    "check": "svelte-check --tsconfig ./tsconfig.json",
    "test": "vitest run",
    "test:watch": "vitest"
  },
  "devDependencies": {
    "@sveltejs/vite-plugin-svelte": "^7.3.1",
    "@tauri-apps/api": "^2.12.4",
    "@tsconfig/svelte": "^5.0.8",
    "jsdom": "^30.1.3",
    "svelte": "^5.57.2",
    "svelte-check": "^4.7.7",
    "typescript": "~5.9.3",
    "vite": "^8.3.4",
    "vitest": "^5.0.5"
  }
}
```

`ui/vite.config.ts`:

```ts
import { defineConfig } from "vite";
import { svelte } from "@sveltejs/vite-plugin-svelte";
import { resolve } from "node:path";

// Two entries: the main window and the wheel overlay window. Tauri uses ui/dist as frontendDist.
export default defineConfig({
  plugins: [svelte()],
  clearScreen: false,
  server: { port: 5173, strictPort: true, fs: { allow: [".."] } }, // the mock in lib/tauri.ts imports ../docs/examples
  build: {
    outDir: "dist",
    emptyOutDir: true,
    target: "es2022",
    rollupOptions: {
      input: { main: resolve(__dirname, "index.html"), halo: resolve(__dirname, "halo.html") },
    },
  },
});
```

`ui/vitest.config.ts`:

```ts
import { defineConfig } from "vitest/config";
import { svelte } from "@sveltejs/vite-plugin-svelte";

export default defineConfig({
  plugins: [svelte({ hot: false })],
  test: { environment: "jsdom", include: ["src/**/*.test.ts"] },
});
```

`ui/svelte.config.js`:

```js
import { vitePreprocess } from "@sveltejs/vite-plugin-svelte";
export default { preprocess: vitePreprocess() };
```

`ui/tsconfig.json`:

```json
{
  "extends": "@tsconfig/svelte/tsconfig.json",
  "compilerOptions": { "target": "ES2022", "module": "ESNext", "moduleResolution": "bundler", "strict": true, "noUncheckedIndexedAccess": true, "resolveJsonModule": true, "types": ["vite/client"] },
  "include": ["src/**/*.ts", "src/**/*.svelte", "vite.config.ts", "vitest.config.ts"]
}
```

- [ ] **Step 3: Write the entry files and a minimal App**

`ui/index.html`:

```html
<!doctype html>
<html lang="zh">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>halokey</title>
</head>
<body>
  <div id="app"></div>
  <script type="module" src="/src/main.ts"></script>
</body>
</html>
```

`ui/halo.html` is the same, with `<title>halo</title>`, `src="/src/halo.ts"`, `<body style="background:transparent">`.

`ui/src/main.ts`:

```ts
import { mount } from "svelte";
import "./app.css";
import App from "./App.svelte";

mount(App, { target: document.getElementById("app")! });
```

`ui/src/halo.ts`:

```ts
import { mount } from "svelte";
import HaloBubbles from "./components/HaloBubbles.svelte";

mount(HaloBubbles, { target: document.body });
```

`ui/src/App.svelte` (temporary phase 1 content, replaced in Task 6):

```svelte
<main><h1>halokey</h1><p>The frontend skeleton is connected.</p></main>
```

`ui/src/app.css`:

```css
:root {
  --bg: #1c1c1e; --panel: #232326; --card: #2a2a2d; --card-on: #3a3a3f; --line: #2c2c30;
  --text: #e8e8ea; --muted: #9a9aa2; --accent: #f2c9b5; --accent-text: #1c1c1e;
  --ok: #7ee787; --bad: #ff7b72; --warn: #fbbf24;
  --radius: 10px; --font: 14px/1.5 -apple-system, "Segoe UI", "Noto Sans CJK SC", "PingFang SC", system-ui, sans-serif;
  --mono: ui-monospace, "JetBrains Mono", Menlo, monospace;
}
:root[data-theme="light"] {
  --bg: #f5f5f7; --panel: #ffffff; --card: #ececf0; --card-on: #d9d9e0; --line: #e1e1e6;
  --text: #1c1c1e; --muted: #6e6e76; --accent: #e8a98a; --accent-text: #1c1c1e;
}
* { box-sizing: border-box; }
html, body { margin: 0; height: 100%; background: var(--bg); color: var(--text); font: var(--font); }
button { font: inherit; color: inherit; background: var(--card); border: 0; border-radius: 8px; padding: 7px 14px; cursor: pointer; }
button:hover { filter: brightness(1.12); }
button.primary { background: var(--accent); color: var(--accent-text); font-weight: 600; }
button:disabled { opacity: .45; cursor: default; filter: none; }
input, select { font: inherit; color: var(--text); background: var(--bg); border: 1px solid var(--line); border-radius: 8px; padding: 6px 10px; }
```

`ui/src/components/HaloBubbles.svelte` (port of the old halo.js, replaced with the segmented ring in phase 3):

```svelte
<script lang="ts">
  import { onMount } from "svelte";
  import { subscribe } from "../lib/tauri";
  type Opt = { label: string };
  let name = $state("");
  let options = $state<Opt[]>([]);
  let selected = $state(0);
  const R = 150, C = 210;
  onMount(() => {
    let un: (() => void) | undefined;
    subscribe((e) => {
      if (e.kind === "haloShow") { name = e.halo.name; options = e.halo.options; selected = e.selected; }
      else if (e.kind === "haloSelect") selected = e.selected;
    }).then((u) => { un = u; });
    return () => un?.();
  });
  // Use style: directives (CSSOM) rather than the style attribute: the production CSP has no 'unsafe-inline', so setAttribute("style") would be blocked.
  const angle = (i: number) => -Math.PI / 2 + (i * 2 * Math.PI) / Math.max(options.length, 1);
  const px = (v: number) => `${v}px`;
</script>

<div class="ring">
  <div class="center">{name}</div>
  {#each options as o, i}
    <div class="opt" class:sel={i === selected} style:left={px(C + R * Math.cos(angle(i)))} style:top={px(C + R * Math.sin(angle(i)))}>{o.label}</div>
  {/each}
</div>
<div class="hint">Turn the knob to choose · press to confirm · any key to cancel</div>

<style>
  :global(html, body) { margin: 0; background: transparent; overflow: hidden; width: 420px; height: 420px; }
  .ring { position: relative; width: 420px; height: 420px; font: 13px/1.3 system-ui, sans-serif; color: #e6e9f0; }
  .center { position: absolute; left: 50%; top: 50%; transform: translate(-50%, -50%); width: 118px; height: 118px; border-radius: 50%; background: rgba(17,20,28,.92); border: 2px solid rgba(242,201,181,.6); display: flex; align-items: center; justify-content: center; text-align: center; font-weight: 600; }
  .opt { position: absolute; width: 96px; height: 96px; margin: -48px 0 0 -48px; border-radius: 50%; background: rgba(27,31,42,.92); border: 2px solid rgba(42,48,64,.9); display: flex; align-items: center; justify-content: center; text-align: center; padding: 8px; transition: transform 90ms, background 90ms; }
  .opt.sel { background: #f2c9b5; color: #0b1220; border-color: #f2c9b5; transform: scale(1.14); font-weight: 700; }
  .hint { position: absolute; left: 0; right: 0; bottom: 6px; text-align: center; color: rgba(230,233,240,.55); font-size: 11px; }
</style>
```

`subscribe` is defined in Task 5; in this task, first put a minimal version in `ui/src/lib/tauri.ts` so that the skeleton compiles:

```ts
export type UiEvent = { kind: string } & Record<string, any>;
export async function subscribe(handler: (e: UiEvent) => void): Promise<() => void> {
  const w = window as any;
  if (!w.__TAURI_INTERNALS__) return () => {};
  const { listen } = await import("@tauri-apps/api/event");
  const un = await listen<UiEvent>("halokey", (ev) => handler(ev.payload));
  return un;
}
```

- [ ] **Step 4: Install dependencies and build**

Run: `cd ~/Desktop/halokey/ui && npm install && npm run build && ls dist`
Expected: the output contains `index.html`, `halo.html`, `assets/`.

- [ ] **Step 5: Connect to Tauri**

Change `build` in `apps/halokey/tauri.conf.json` to:

```json
"build": {
  "beforeDevCommand": "npm --prefix ../../ui run dev",
  "beforeBuildCommand": "npm --prefix ../../ui run build",
  "devUrl": "http://localhost:5173",
  "frontendDist": "../../ui/dist"
}
```

Add `"devCsp": null` to `app.security` (during development Vite needs ws and inline scripts); the production CSP does not change. Change `width/height` of `app.windows[0]` to 1100×760 and `minWidth/minHeight` to 960×640.

Append to `.gitignore`:

```
ui/node_modules/
ui/dist/
```

Insert before the "Format" step in `.github/workflows/ci.yml`:

```yaml
      - uses: actions/setup-node@v4
        with:
          node-version: 22
          cache: npm
          cache-dependency-path: ui/package-lock.json
      - name: Frontend
        working-directory: ui
        run: |
          npm ci
          npm run check
          npm test
          npm run build
```

- [ ] **Step 6: Verify that Tauri can package and start**

Run: `cd ~/Desktop/halokey && source ~/.cargo/env && cargo build -p halokey-app && pkill -x halokey-app; (DISPLAY=:1 nohup ./target/debug/halokey-app > /tmp/halokey-app.log 2>&1 &); sleep 4; pgrep -x halokey-app`
Expected: the process stays alive; opening the settings window from the tray shows "The frontend skeleton is connected."; pressing the knob still brings up the halo (bubble version).

- [ ] **Step 7: Commit**

```bash
git add -A && git commit -m "build(ui): Svelte 5 + Vite frontend skeleton wired into Tauri

Co-Authored-By: Claude Fable 5.1 <noreply@anthropic.com>"
```

---

### Task 2: Config types and labels

**Files:**
- Create: `ui/src/model/keymap.ts`, `ui/src/model/labels.ts`
- Test: `ui/src/model/__tests__/keymap.test.ts`, `ui/src/model/__tests__/labels.test.ts`

**Interfaces:**
- Produces:
  - `type KeyEntry = { type: number; code: number }`
  - `type HostAction = { keyboard: { _0: KeyEntry[] } } | { application: { _0: ApplicationTarget } } | { macro: { _0: MacroStep[] } } | { library: { _0: string } } | { momentaryLayer: { _0: number } } | { pointerMove: { _0: { dx: number; dy: number } } } | { halo: { _0: string } } | { [other: string]: unknown }` (the last member lets unknown actions through)
  - `type ControlActionMap`, `type HostLayer`, `type Halo`, `type HostKeymap` (field names consistent with Rust's camelCase)
  - `actionKind(a: HostAction): string`, `effectivePress(c: ControlActionMap): HostAction`, `effectiveDouble(c)`, `effectiveLong(c)` (the latter two may return `null`)
  - `labels.ts`: `CONTROL_NAMES: readonly string[]` (6 items), `keyName(e: KeyEntry): string`, `actionLabel(a: HostAction | null, entries?: KeyEntry[] | null, halos?: Halo[]): string`, `GESTURES = ["press","double","long"] as const`, `type Gesture`

- [ ] **Step 1: Write the failing tests**

`ui/src/model/__tests__/keymap.test.ts`:

```ts
import { describe, it, expect } from "vitest";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { effectivePress, effectiveDouble, actionKind, type HostKeymap } from "../keymap";

const example = (name: string): HostKeymap =>
  JSON.parse(readFileSync(resolve(__dirname, "../../../../docs/examples", name), "utf8"));

describe("keymap types", () => {
  it("round-trips every example without losing fields", () => {
    for (const f of ["knob-moves-pointer.json", "switch-apps-and-macro.json", "halo-menu.json"]) {
      const raw = readFileSync(resolve(__dirname, "../../../../docs/examples", f), "utf8");
      const map: HostKeymap = JSON.parse(raw);
      expect(JSON.parse(JSON.stringify(map))).toEqual(JSON.parse(raw));
      expect(map.controls).toHaveLength(6);
    }
  });
  it("resolves effective actions and keeps unknown kinds", () => {
    const map = example("halo-menu.json");
    const knob = map.controls.find((c) => c.index === 3)!;
    expect(actionKind(effectivePress(knob))).toBe("halo");
    expect(effectiveDouble(knob)).toBeNull();
    const weird = { futureAction: { _0: 1 } } as any;
    expect(actionKind(weird)).toBe("futureAction");
  });
});
```

`ui/src/model/__tests__/labels.test.ts`:

```ts
import { describe, it, expect } from "vitest";
import { keyName, actionLabel, CONTROL_NAMES } from "../labels";

describe("labels", () => {
  it("names keys, mouse entries and actions", () => {
    expect(CONTROL_NAMES).toHaveLength(6);
    expect(keyName({ type: 2, code: 0x28 })).toBe("Enter");
    expect(keyName({ type: 2, code: 0x04 })).toBe("A");
    expect(keyName({ type: 2, code: 0x68 })).toBe("F13");
    expect(keyName({ type: 7, code: 6 })).toBe("滚轮↓");
    expect(keyName({ type: 9, code: 1 })).toBe("类型9 0x01");
    expect(actionLabel(null, [{ type: 2, code: 0xe3 }, { type: 2, code: 0x04 }])).toBe("⌘A");
    expect(actionLabel(null, [{ type: 2, code: 0 }])).toBe("无");
    expect(actionLabel({ pointerMove: { _0: { dx: 0, dy: 40 } } })).toBe("指针 ↓40");
    expect(actionLabel({ halo: { _0: "main" } }, null, [{ id: "main", name: "Main menu", options: [] }])).toBe("光环「Main menu」");
    expect(actionLabel({ futureAction: { _0: 1 } } as any)).toBe("复杂动作");
  });
});
```

- [ ] **Step 2: Run and confirm they fail**

Run: `cd ui && npx vitest run src/model`
Expected: FAIL, modules `../keymap` / `../labels` not found.

- [ ] **Step 3: Implement keymap.ts**

```ts
// Types corresponding one-to-one to Rust HostKeymap; the frontend only reads and writes this shape and does no semantic validation (validation is in Rust).
export type KeyEntry = { type: number; code: number };
export type ApplicationTarget = { bundleIdentifier: string; path: string; name: string };
export type MacroStep =
  | { keyboard: { _0: KeyEntry[] } }
  | { application: { _0: ApplicationTarget } }
  | { delay: { _0: number } };
export type PointerDelta = { dx: number; dy: number };
export type HostAction =
  | { keyboard: { _0: KeyEntry[] } }
  | { application: { _0: ApplicationTarget } }
  | { macro: { _0: MacroStep[] } }
  | { library: { _0: string } }
  | { momentaryLayer: { _0: number } }
  | { pointerMove: { _0: PointerDelta } }
  | { halo: { _0: string } }
  | { [other: string]: unknown };
export type Behavior = "hold" | "tap" | "burst";
export type Gesture = "press" | "double" | "long";
export const GESTURES: readonly Gesture[] = ["press", "double", "long"];

export type ControlActionMap = {
  index: number;
  press: KeyEntry[];
  doublePress?: KeyEntry[] | null;
  longPress?: KeyEntry[] | null;
  pressAction?: HostAction | null;
  doublePressAction?: HostAction | null;
  longPressAction?: HostAction | null;
  pressBehavior?: Behavior;
  pressTapCount?: number;
  doublePressBehavior?: Behavior;
  doublePressTapCount?: number;
  longPressBehavior?: Behavior;
  longPressTapCount?: number;
  inheritedGestures?: ("press" | "doublePress" | "longPress")[];
};
export type HostLayer = { id: number; controls: ControlActionMap[] };
export type NamedHostAction = { id: string; name: string; slot: number; action: HostAction };
export type HaloOption = { label: string; action: HostAction };
export type Halo = { id: string; name: string; options: HaloOption[] };
export type HostKeymap = {
  version: number;
  controls: ControlActionMap[];
  layers?: HostLayer[];
  actionLibrary?: NamedHostAction[];
  halos?: Halo[];
  doublePressWindow: number;
  longPressThreshold: number;
};

export function actionKind(a: HostAction): string {
  return Object.keys(a)[0] ?? "unknown";
}
export function actionValue<T = unknown>(a: HostAction): T {
  return (a as any)[actionKind(a)]?._0 as T;
}
export function effectivePress(c: ControlActionMap): HostAction {
  return c.pressAction ?? { keyboard: { _0: c.press } };
}
export function effectiveDouble(c: ControlActionMap): HostAction | null {
  return c.doublePressAction ?? (c.doublePress ? { keyboard: { _0: c.doublePress } } : null);
}
export function effectiveLong(c: ControlActionMap): HostAction | null {
  return c.longPressAction ?? (c.longPress ? { keyboard: { _0: c.longPress } } : null);
}
export const isRotation = (index: number) => index === 4 || index === 5;
```

- [ ] **Step 4: Implement labels.ts**

```ts
import { actionKind, actionValue, type HostAction, type KeyEntry, type Halo, type ApplicationTarget, type PointerDelta } from "./keymap";

export const CONTROL_NAMES = ["顶部按键", "中间按键", "底部按键", "旋钮按下", "右旋", "左旋"] as const;
const SPECIAL: Record<number, string> = {
  0x00: "无", 0x01: "无效码", 0x28: "Enter", 0x29: "Esc", 0x2a: "⌫", 0x2b: "Tab", 0x2c: "Space", 0x2d: "−", 0x2e: "=", 0x2f: "[", 0x30: "]",
  0x31: "\\", 0x32: "Non-US #", 0x33: ";", 0x34: "'", 0x35: "`", 0x36: ",", 0x37: ".", 0x38: "/", 0x39: "Caps Lock",
  0x46: "Print Screen", 0x47: "Scroll Lock", 0x48: "Pause", 0x49: "Insert", 0x4a: "Home", 0x4b: "Page Up", 0x4c: "Delete", 0x4d: "End",
  0x4e: "Page Down", 0x4f: "→", 0x50: "←", 0x51: "↓", 0x52: "↑", 0x53: "Num Lock", 0x54: "KP /", 0x55: "KP *", 0x56: "KP −", 0x57: "KP +",
  0x58: "KP Enter", 0x62: "KP 0", 0x63: "KP .", 0x65: "Menu",
  0xe0: "左 Control", 0xe1: "左 Shift", 0xe2: "左 Alt", 0xe3: "左 Super", 0xe4: "右 Control", 0xe5: "右 Shift", 0xe6: "右 Alt", 0xe7: "右 Super",
};
const MOUSE = ["左键", "右键", "中键", "鼠标键 4", "鼠标键 5", "滚轮↑", "滚轮↓"];
const MOD_SYMBOL: Record<number, string> = { 0xe0: "⌃", 0xe1: "⇧", 0xe2: "⌥", 0xe3: "⌘" };

export function keyName(e: KeyEntry): string {
  if (e.type === 7) return MOUSE[e.code] ?? `鼠标 0x${e.code.toString(16).padStart(2, "0")}`;
  if (e.type !== 2) return `类型${e.type} 0x${e.code.toString(16).padStart(2, "0")}`;
  const c = e.code;
  if (SPECIAL[c]) return SPECIAL[c];
  if (c >= 0x04 && c <= 0x1d) return String.fromCharCode(65 + c - 4);
  if (c >= 0x1e && c <= 0x27) return String((c - 0x1d) % 10);
  if (c >= 0x3a && c <= 0x45) return `F${c - 0x39}`;
  if (c >= 0x59 && c <= 0x61) return `KP ${c - 0x58}`;
  if (c >= 0x68 && c <= 0x73) return `F${c - 0x68 + 13}`;
  return `0x${c.toString(16).padStart(2, "0")}`;
}

export function entriesLabel(entries: KeyEntry[]): string {
  const active = entries.filter((e) => !(e.type === 2 && e.code === 0));
  if (!active.length) return "无";
  const mods = active.filter((e) => e.type === 2 && MOD_SYMBOL[e.code]).map((e) => MOD_SYMBOL[e.code]).join("");
  const rest = active.filter((e) => !(e.type === 2 && MOD_SYMBOL[e.code])).map(keyName).join(" + ");
  return mods && rest ? `${mods}${rest}` : mods || rest;
}

export function actionLabel(a: HostAction | null, entries?: KeyEntry[] | null, halos?: Halo[]): string {
  if (!a) return entries ? entriesLabel(entries) : "无";
  switch (actionKind(a)) {
    case "keyboard": return entriesLabel(actionValue<KeyEntry[]>(a));
    case "application": return `切换到 ${actionValue<ApplicationTarget>(a).name}`;
    case "macro": return `宏（${(actionValue<unknown[]>(a)).length} 步）`;
    case "library": return `动作库 ${String(actionValue<string>(a)).slice(0, 8)}`;
    case "momentaryLayer": return `MO(${actionValue<number>(a)})`;
    case "pointerMove": {
      const { dx, dy } = actionValue<PointerDelta>(a);
      const parts = [dx ? `${dx > 0 ? "→" : "←"}${Math.abs(dx)}` : "", dy ? `${dy > 0 ? "↓" : "↑"}${Math.abs(dy)}` : ""].filter(Boolean);
      return `指针 ${parts.join(" ")}`;
    }
    case "halo": { const id = actionValue<string>(a); return `光环「${halos?.find((h) => h.id === id)?.name ?? id}」`; }
    default: return "复杂动作";
  }
}
```

- [ ] **Step 5: Run the tests**

Run: `cd ui && npx vitest run src/model`
Expected: PASS (2 files).

- [ ] **Step 6: Commit**

```bash
git add ui/src/model && git commit -m "feat(ui): keymap types and labels with example round-trip tests

Co-Authored-By: Claude Fable 5.1 <noreply@anthropic.com>"
```

---

### Task 3: Categories and keycap tables of the keycode palette

**Files:**
- Create: `ui/src/model/codes.ts`
- Test: `ui/src/model/__tests__/codes.test.ts`

**Interfaces:**
- Produces: `type Keycap = { label: string; entry: KeyEntry }`, `type Category = { id: CategoryId; name: string; keycaps?: Keycap[] }`, `CATEGORIES: Category[]` (order: Common, Letters, F keys, Keypad, Mouse | Combo, Layer, APP, Macro, Halo, Pointer), `CategoryId = "common"|"letters"|"fkeys"|"keypad"|"mouse"|"combo"|"layer"|"app"|"macro"|"halo"|"pointer"`, `isAllowedKeyboardCode(code: number): boolean` (consistent with Rust `is_allowed_keyboard_code`).

- [ ] **Step 1: Write the failing tests**

```ts
import { describe, it, expect } from "vitest";
import { CATEGORIES, isAllowedKeyboardCode } from "../codes";

describe("codes", () => {
  it("lists categories in the agreed order", () => {
    expect(CATEGORIES.map((c) => c.id)).toEqual(["common", "letters", "fkeys", "keypad", "mouse", "combo", "layer", "app", "macro", "halo", "pointer"]);
  });
  it("keycaps use only allowed codes and have no duplicates", () => {
    const seen = new Set<string>();
    for (const c of CATEGORIES) for (const k of c.keycaps ?? []) {
      const key = `${k.entry.type}:${k.entry.code}`;
      expect(seen.has(key), key).toBe(false);
      seen.add(key);
      if (k.entry.type === 2) expect(isAllowedKeyboardCode(k.entry.code), key).toBe(true);
      else expect(k.entry.type).toBe(7);
    }
    expect(seen.size).toBeGreaterThan(90);
  });
  it("mirrors the Rust allowed-code predicate", () => {
    expect(isAllowedKeyboardCode(0x00)).toBe(true);
    expect(isAllowedKeyboardCode(0x02)).toBe(false);
    expect(isAllowedKeyboardCode(0x64)).toBe(false);
    expect(isAllowedKeyboardCode(0x65)).toBe(true);
    expect(isAllowedKeyboardCode(0x73)).toBe(true);
    expect(isAllowedKeyboardCode(0x74)).toBe(false);
    expect(isAllowedKeyboardCode(0xe7)).toBe(true);
  });
});
```

- [ ] **Step 2: Run and confirm they fail** — `cd ui && npx vitest run src/model/__tests__/codes.test.ts` → FAIL.

- [ ] **Step 3: Implement codes.ts**

```ts
import type { KeyEntry } from "./keymap";
import { keyName } from "./labels";

export type Keycap = { label: string; entry: KeyEntry };
export type CategoryId = "common" | "letters" | "fkeys" | "keypad" | "mouse" | "combo" | "layer" | "app" | "macro" | "halo" | "pointer";
export type Category = { id: CategoryId; name: string; keycaps?: Keycap[] };

// Keep consistent with crates/proto keyconfig::is_allowed_keyboard_code.
export function isAllowedKeyboardCode(code: number): boolean {
  return code === 0 || code === 1 || (code >= 0x04 && code <= 0x63) || code === 0x65 || (code >= 0x68 && code <= 0x73) || (code >= 0xe0 && code <= 0xe7);
}
const kb = (code: number, label?: string): Keycap => ({ label: label ?? keyName({ type: 2, code }), entry: { type: 2, code } });
const range = (from: number, to: number) => Array.from({ length: to - from + 1 }, (_, i) => kb(from + i));

export const CATEGORIES: Category[] = [
  { id: "common", name: "常用", keycaps: [kb(0x28), kb(0x29), kb(0x2a), kb(0x2b), kb(0x2c), kb(0x39), kb(0x65), kb(0x46), kb(0x47), kb(0x48), kb(0x49), kb(0x4a), kb(0x4b), kb(0x4c), kb(0x4d), kb(0x4e), kb(0x4f), kb(0x50), kb(0x51), kb(0x52), ...range(0xe0, 0xe7), kb(0x01)] },
  { id: "letters", name: "字母", keycaps: [...range(0x04, 0x1d), ...range(0x1e, 0x27), ...range(0x2d, 0x38)] },
  { id: "fkeys", name: "功能键", keycaps: [...range(0x3a, 0x45), ...range(0x68, 0x73)] },
  { id: "keypad", name: "数字键盘", keycaps: range(0x53, 0x63) },
  { id: "mouse", name: "鼠标", keycaps: Array.from({ length: 7 }, (_, code) => ({ label: keyName({ type: 7, code }), entry: { type: 7, code } })) },
  { id: "combo", name: "组合键" },
  { id: "layer", name: "Layer" },
  { id: "app", name: "APP" },
  { id: "macro", name: "宏" },
  { id: "halo", name: "光环" },
  { id: "pointer", name: "指针" },
];
```

- [ ] **Step 4: Run the tests** → PASS.
- [ ] **Step 5: Commit** `git add ui/src/model && git commit -m "feat(ui): palette categories and keycap tables"` (with Co-Authored-By).

---

### Task 4: Keymap draft reducer

**Files:**
- Create: `ui/src/model/draft.ts`
- Test: `ui/src/model/__tests__/draft.test.ts`

**Interfaces:**
- Produces:
  - `type Selection = { layer: number; index: number; gesture: Gesture }`
  - `type Draft = { saved: HostKeymap | null; map: HostKeymap | null; selection: Selection; dirty: boolean }`
  - `initialDraft(): Draft`
  - `loadSaved(d, map): Draft` (when dirty, does not replace `map` and only updates `saved`)
  - `select(d, sel): Draft`
  - `assignEntries(d, entries: KeyEntry[]): Draft` (writes to the selected gesture; on a non-base layer without a record, creates an override record)
  - `assignAction(d, action: HostAction): Draft`
  - `clearGesture(d): Draft` (press = `[{type:2,code:0}]`, double / long press = delete)
  - `setTransparent(d): Draft` (non-base layers: adds the gesture to `inheritedGestures`; no-op on the base layer)
  - `setBehavior(d, b: Behavior): Draft`, `setTapCount(d, n: number): Draft`
  - `revert(d): Draft` (back to saved), `markSaved(d): Draft`
  - `controlAt(map, layer, index): ControlActionMap | undefined`, `resolvedControl(map, layer, index): ControlActionMap` (the base layer overlaid with that layer's overrides, for display on the cards)

- [ ] **Step 1: Write the failing tests**

```ts
import { describe, it, expect } from "vitest";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { initialDraft, loadSaved, select, assignEntries, assignAction, clearGesture, setTransparent, setBehavior, setTapCount, revert, markSaved, controlAt, resolvedControl } from "../draft";
import type { HostKeymap } from "../keymap";

const load = (): HostKeymap => JSON.parse(readFileSync(resolve(__dirname, "../../../../docs/examples/halo-menu.json"), "utf8"));

describe("draft reducer", () => {
  it("loads, selects, assigns and tracks dirty", () => {
    let d = loadSaved(initialDraft(), load());
    expect(d.dirty).toBe(false);
    d = select(d, { layer: 0, index: 1, gesture: "press" });
    d = assignEntries(d, [{ type: 2, code: 0x2b }]);
    expect(d.dirty).toBe(true);
    expect(controlAt(d.map!, 0, 1)!.press).toEqual([{ type: 2, code: 0x2b }]);
    expect(controlAt(d.map!, 0, 1)!.pressAction).toBeUndefined();
    d = assignAction(d, { pointerMove: { _0: { dx: 20, dy: 0 } } });
    expect(controlAt(d.map!, 0, 1)!.pressAction).toEqual({ pointerMove: { _0: { dx: 20, dy: 0 } } });
    d = revert(d);
    expect(d.dirty).toBe(false);
    expect(controlAt(d.map!, 0, 1)!.press).toEqual(load().controls[1].press);
  });
  it("does not overwrite a dirty draft when a new saved map arrives", () => {
    let d = loadSaved(initialDraft(), load());
    d = assignEntries(select(d, { layer: 0, index: 0, gesture: "press" }), [{ type: 2, code: 0x04 }]);
    const incoming = load(); incoming.doublePressWindow = 0.3;
    d = loadSaved(d, incoming);
    expect(d.map!.doublePressWindow).toBe(0.25);
    expect(d.saved!.doublePressWindow).toBe(0.3);
    d = markSaved(d);
    expect(d.dirty).toBe(false);
  });
  it("creates layer overrides on demand and supports transparency", () => {
    let d = loadSaved(initialDraft(), load());
    d = select(d, { layer: 2, index: 1, gesture: "long" });
    d = assignEntries(d, [{ type: 2, code: 0x29 }]);
    const layer = d.map!.layers!.find((l) => l.id === 2)!;
    expect(layer.controls).toHaveLength(1);
    expect(layer.controls[0]!.longPress).toEqual([{ type: 2, code: 0x29 }]);
    expect(layer.controls[0]!.inheritedGestures).toEqual(["press", "doublePress"]);
    expect(resolvedControl(d.map!, 2, 1).press).toEqual(load().controls[1].press);
    d = setTransparent(select(d, { layer: 2, index: 1, gesture: "long" }));
    expect(controlAt(d.map!, 2, 1)!.inheritedGestures).toEqual(["press", "doublePress", "longPress"]);
    expect(controlAt(d.map!, 2, 1)!.longPress).toBeUndefined();
  });
  it("clears gestures, rejects rotation extras and clamps tap counts", () => {
    let d = loadSaved(initialDraft(), load());
    d = clearGesture(select(d, { layer: 0, index: 0, gesture: "press" }));
    expect(controlAt(d.map!, 0, 0)!.press).toEqual([{ type: 2, code: 0 }]);
    d = clearGesture(select(d, { layer: 0, index: 0, gesture: "double" }));
    expect(controlAt(d.map!, 0, 0)!.doublePress).toBeUndefined();
    const before = JSON.stringify(d.map);
    d = assignEntries(select(d, { layer: 0, index: 4, gesture: "long" }), [{ type: 2, code: 0x04 }]);
    expect(JSON.stringify(d.map)).toBe(before);
    d = setBehavior(select(d, { layer: 0, index: 4, gesture: "press" }), "burst");
    expect(controlAt(d.map!, 0, 4)!.pressBehavior).toBe("burst");
    const beforeHold = JSON.stringify(d.map);
    d = setBehavior(select(d, { layer: 0, index: 4, gesture: "press" }), "hold");
    d = setBehavior(select(d, { layer: 0, index: 0, gesture: "double" }), "hold");
    expect(JSON.stringify(d.map)).toBe(beforeHold);
    d = setTapCount(select(d, { layer: 0, index: 0, gesture: "press" }), 99);
    expect(controlAt(d.map!, 0, 0)!.pressTapCount).toBe(20);
  });
});
```

- [ ] **Step 2: Run and confirm they fail** → FAIL.

- [ ] **Step 3: Implement draft.ts**

```ts
import type { Behavior, ControlActionMap, Gesture, HostAction, HostKeymap, KeyEntry } from "./keymap";
import { isRotation } from "./keymap";

export type Selection = { layer: number; index: number; gesture: Gesture };
export type Draft = { saved: HostKeymap | null; map: HostKeymap | null; selection: Selection; dirty: boolean };

const clone = <T>(v: T): T => JSON.parse(JSON.stringify(v));
const GKEY = { press: "press", double: "doublePress", long: "longPress" } as const;
const AKEY = { press: "pressAction", double: "doublePressAction", long: "longPressAction" } as const;
const BKEY = { press: "pressBehavior", double: "doublePressBehavior", long: "longPressBehavior" } as const;
const CKEY = { press: "pressTapCount", double: "doublePressTapCount", long: "longPressTapCount" } as const;

export const initialDraft = (): Draft => ({ saved: null, map: null, selection: { layer: 0, index: 0, gesture: "press" }, dirty: false });

export function loadSaved(d: Draft, map: HostKeymap): Draft {
  return { ...d, saved: clone(map), map: d.dirty && d.map ? d.map : clone(map) };
}
export const select = (d: Draft, selection: Selection): Draft => ({ ...d, selection });
export const revert = (d: Draft): Draft => ({ ...d, map: d.saved ? clone(d.saved) : null, dirty: false });
export const markSaved = (d: Draft): Draft => ({ ...d, saved: d.map ? clone(d.map) : null, dirty: false });

export function controlAt(map: HostKeymap, layer: number, index: number): ControlActionMap | undefined {
  if (layer === 0) return map.controls.find((c) => c.index === index);
  return map.layers?.find((l) => l.id === layer)?.controls.find((c) => c.index === index);
}

/** The base layer overlaid with that layer's overrides, for display only. */
export function resolvedControl(map: HostKeymap, layer: number, index: number): ControlActionMap {
  const base = clone(map.controls.find((c) => c.index === index)!);
  const over = layer === 0 ? undefined : controlAt(map, layer, index);
  if (!over) return base;
  const inh = new Set(over.inheritedGestures ?? []);
  if (!inh.has("press")) Object.assign(base, { press: over.press, pressAction: over.pressAction, pressBehavior: over.pressBehavior, pressTapCount: over.pressTapCount });
  if (!inh.has("doublePress")) Object.assign(base, { doublePress: over.doublePress, doublePressAction: over.doublePressAction, doublePressBehavior: over.doublePressBehavior, doublePressTapCount: over.doublePressTapCount });
  if (!inh.has("longPress")) Object.assign(base, { longPress: over.longPress, longPressAction: over.longPressAction, longPressBehavior: over.longPressBehavior, longPressTapCount: over.longPressTapCount });
  return base;
}

/** Get a writable control record; on a non-base layer without a record, create a fully transparent override record. */
function writable(map: HostKeymap, layer: number, index: number): ControlActionMap {
  if (layer === 0) return map.controls.find((c) => c.index === index)!;
  map.layers ??= [];
  let l = map.layers.find((x) => x.id === layer);
  if (!l) { l = { id: layer, controls: [] }; map.layers.push(l); map.layers.sort((a, b) => a.id - b.id); }
  let c = l.controls.find((x) => x.index === index);
  if (!c) { c = { index, press: [{ type: 2, code: 0 }], inheritedGestures: ["press", "doublePress", "longPress"] }; l.controls.push(c); }
  return c;
}

function mutate(d: Draft, f: (map: HostKeymap, c: ControlActionMap, g: Gesture) => boolean): Draft {
  if (!d.map) return d;
  const { layer, index, gesture } = d.selection;
  if (isRotation(index) && gesture !== "press") return d;
  const map = clone(d.map);
  const c = writable(map, layer, index);
  if (!f(map, c, gesture)) return d;
  return { ...d, map, dirty: true };
}
const uninherit = (c: ControlActionMap, g: Gesture) => { c.inheritedGestures = (c.inheritedGestures ?? []).filter((x) => x !== GKEY[g]); if (!c.inheritedGestures.length) delete c.inheritedGestures; };

export const assignEntries = (d: Draft, entries: KeyEntry[]) => mutate(d, (_m, c, g) => {
  uninherit(c, g); (c as any)[GKEY[g]] = entries; delete (c as any)[AKEY[g]]; return true;
});
export const assignAction = (d: Draft, action: HostAction) => mutate(d, (_m, c, g) => {
  uninherit(c, g); (c as any)[AKEY[g]] = action; if (g !== "press") delete (c as any)[GKEY[g]]; return true;
});
export const clearGesture = (d: Draft) => mutate(d, (_m, c, g) => {
  uninherit(c, g); delete (c as any)[AKEY[g]];
  if (g === "press") c.press = [{ type: 2, code: 0 }]; else delete (c as any)[GKEY[g]];
  return true;
});
export const setTransparent = (d: Draft) => mutate(d, (_m, c, g) => {
  if (d.selection.layer === 0) return false;
  delete (c as any)[AKEY[g]]; if (g !== "press") delete (c as any)[GKEY[g]];
  const set = new Set(c.inheritedGestures ?? []); set.add(GKEY[g]);
  c.inheritedGestures = (["press", "doublePress", "longPress"] as const).filter((k) => set.has(k));
  return true;
});
export const setBehavior = (d: Draft, b: Behavior) => mutate(d, (_m, c, g) => {
  if (isRotation(d.selection.index) && b === "hold") return false;
  if (g === "double" && b === "hold") return false;
  (c as any)[BKEY[g]] = b; return true;
});
export const setTapCount = (d: Draft, n: number) => mutate(d, (_m, c, g) => {
  (c as any)[CKEY[g]] = Math.min(20, Math.max(2, Math.round(n))); return true;
});
```

Note that `setBehavior` returns false for both "rotation + hold" and "double press + hold", and the draft stays exactly as it is (the test confirms this with a JSON snapshot).

- [ ] **Step 4: Run the tests** → PASS (4 cases).
- [ ] **Step 5: Commit** `git add ui/src/model && git commit -m "feat(ui): keymap draft reducer with layer overrides and transparency"`.

---

### Task 5: Tauri bridge and browser mock

**Files:**
- Modify: `ui/src/lib/tauri.ts` (replaces the minimal version from Task 1)
- Test: `ui/src/lib/__tests__/tauri.test.ts`

**Interfaces:**
- Produces:
  - `type UiSnapshot = { connected: boolean; online: boolean | null; battery: [number | null, number, boolean | null] | null; heartbeats: number; echoes: number; injected: number; lastError: string | null; configPath: string; paused: boolean; standby: boolean | null; link: boolean | null; activeLayers: number[] }`
  - `type UiEvent = {kind:"connected"}|{kind:"disconnected"}|{kind:"key";control:number;name:string;pressed:boolean;at:number}|{kind:"battery";percent:number|null;millivolts:number;charging:boolean|null}|{kind:"haloShow";halo:Halo;selected:number}|{kind:"haloSelect";selected:number}|{kind:"haloHide"}|{kind:"error";text:string}|{kind:"paused"}|{kind:"resumed"}|{kind:"stopped"}`
  - `api.snapshot(): Promise<UiSnapshot>`, `api.getKeymap(): Promise<HostKeymap>`, `api.validateKeymap(map): Promise<void>` (on failure rejects with a readable error), `api.saveKeymap(map): Promise<void>`, `api.deviceInfo()`, `api.powerInfo()`, `api.getSettings()`, `api.setIdleMinutes(n)`, `api.getAutostart()`, `api.setAutostart(b)`
  - `subscribe(handler): Promise<() => void>`, `isTauri(): boolean`
  - mock: without Tauri, `api.*` returns in-memory data (the content of `docs/examples/halo-menu.json`, bundled via import), `validateKeymap` does the most basic check (6 controls), and `subscribe` pushes a fake key event every 3 seconds.

- [ ] **Step 1: Write the failing tests**

```ts
import { describe, it, expect } from "vitest";
import { api, isTauri } from "../tauri";

describe("tauri bridge (mock mode in jsdom)", () => {
  it("reports no tauri and serves a keymap", async () => {
    expect(isTauri()).toBe(false);
    const map = await api.getKeymap();
    expect(map.controls).toHaveLength(6);
    const snap = await api.snapshot();
    expect(snap.connected).toBe(true);
    expect(Array.isArray(snap.activeLayers)).toBe(true);
  });
  it("validates and saves in memory", async () => {
    const map = await api.getKeymap();
    await expect(api.validateKeymap({ ...map, controls: map.controls.slice(0, 5) })).rejects.toMatch(/six controls/);
    map.doublePressWindow = 0.3;
    await api.saveKeymap(map);
    expect((await api.getKeymap()).doublePressWindow).toBe(0.3);
  });
});
```

- [ ] **Step 2: Run and confirm they fail** → FAIL.

- [ ] **Step 3: Implement tauri.ts**

```ts
import type { HostKeymap, Halo } from "../model/keymap";
import example from "../../../docs/examples/halo-menu.json";

export type UiSnapshot = { connected: boolean; online: boolean | null; battery: [number | null, number, boolean | null] | null; heartbeats: number; echoes: number; injected: number; lastError: string | null; configPath: string; paused: boolean; standby: boolean | null; link: boolean | null; activeLayers: number[] };
export type UiEvent =
  | { kind: "connected" } | { kind: "disconnected" }
  | { kind: "key"; control: number; name: string; pressed: boolean; at: number }
  | { kind: "battery"; percent: number | null; millivolts: number; charging: boolean | null }
  | { kind: "haloShow"; halo: Halo; selected: number } | { kind: "haloSelect"; selected: number } | { kind: "haloHide" }
  | { kind: "error"; text: string } | { kind: "paused" } | { kind: "resumed" } | { kind: "stopped" };
export type UiLight = { kind: number; workTime: number; breatheLevel: number; breatheBrightness: number; alwaysOnBrightness: number };
export type UiLighting = { mode: number; brightness: number; lights: UiLight[] };
export type UiDeviceInfo = { firmware: string | null; dongleFirmware: string | null; noiseReduction: number[] | null; lighting: UiLighting | null; errors: string[] };
export type UiPower = { standby: boolean | null; standbyDelay: number | null; sleepDelay: number | null; micEnabled: boolean | null; noiseReduction: number | null; errors: string[] };
export type AppSettings = { idleMinutes: number };

export const isTauri = () => typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

async function invoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  const { invoke } = await import("@tauri-apps/api/core");
  return invoke<T>(cmd, args);
}

// In a browser (npm run dev / vitest) there is no Tauri; in-memory data lets the interface run.
let memory: HostKeymap = JSON.parse(JSON.stringify(example));
const mockSnapshot = (): UiSnapshot => ({ connected: true, online: true, battery: [60, 3791, false], heartbeats: 1024, echoes: 1024, injected: 58, lastError: null, configPath: "~/.config/halokey/keymap.json", paused: false, standby: false, link: true, activeLayers: [] });
function mockValidate(map: HostKeymap): void {
  const idx = new Set(map.controls.map((c) => c.index));
  if (map.controls.length !== 6 || idx.size !== 6) throw "The config must contain exactly six controls, and each control may appear only once.";
}

export const api = {
  snapshot: (): Promise<UiSnapshot> => isTauri() ? invoke("snapshot") : Promise.resolve(mockSnapshot()),
  getKeymap: (): Promise<HostKeymap> => isTauri() ? invoke("get_keymap") : Promise.resolve(JSON.parse(JSON.stringify(memory))),
  validateKeymap: async (keymap: HostKeymap): Promise<void> => { if (isTauri()) return invoke("validate_keymap", { keymap }); mockValidate(keymap); },
  saveKeymap: async (keymap: HostKeymap): Promise<void> => { if (isTauri()) return invoke("save_keymap", { keymap }); mockValidate(keymap); memory = JSON.parse(JSON.stringify(keymap)); },
  deviceInfo: (): Promise<UiDeviceInfo> => isTauri() ? invoke("device_info") : Promise.resolve({ firmware: "4.4.2", dongleFirmware: "4.4.2", noiseReduction: [1, 64, 6, 232], lighting: { mode: 2, brightness: 14, lights: [] }, errors: [] }),
  powerInfo: (): Promise<UiPower> => isTauri() ? invoke("power_info") : Promise.resolve({ standby: false, standbyDelay: 300, sleepDelay: 3600, micEnabled: true, noiseReduction: 1, errors: [] }),
  getSettings: (): Promise<AppSettings> => isTauri() ? invoke("get_settings") : Promise.resolve({ idleMinutes: 5 }),
  setIdleMinutes: (minutes: number): Promise<void> => isTauri() ? invoke("set_idle_minutes", { minutes }) : Promise.resolve(),
  getAutostart: (): Promise<boolean> => isTauri() ? invoke("get_autostart") : Promise.resolve(false),
  setAutostart: (enabled: boolean): Promise<boolean> => isTauri() ? invoke("set_autostart", { enabled }) : Promise.resolve(enabled),
};

export async function subscribe(handler: (e: UiEvent) => void): Promise<() => void> {
  if (!isTauri()) {
    const timer = setInterval(() => handler({ kind: "key", control: 4, name: "右旋", pressed: true, at: performance.now() / 1000 }), 3000);
    return () => clearInterval(timer);
  }
  const { listen } = await import("@tauri-apps/api/event");
  return listen<UiEvent>("halokey", (ev) => handler(ev.payload));
}
```

- [ ] **Step 4: Run the tests** → PASS. `npm run check` must pass too (`resolveJsonModule` is already on).
- [ ] **Step 5: Commit** `git add ui/src/lib && git commit -m "feat(ui): typed Tauri bridge with an in-browser mock"`.

---

### Task 6: Theme, top bar, page switching and i18n

**Files:**
- Create: `ui/src/lib/i18n.ts`, `ui/src/components/TopBar.svelte`, `ui/src/pages/Keymap.svelte` (placeholder), `ui/src/pages/Settings.svelte` (placeholder)
- Modify: `ui/src/App.svelte`
- Test: `ui/src/lib/__tests__/i18n.test.ts`

**Interfaces:**
- Produces: `t(zh: string): string`, `lang(): "zh"|"en"`, `setLang(l)` (stored in localStorage `halokey.lang`, triggers the `window` event `halokey-lang`), `EN: Record<string,string>`; `TopBar` props: `{ page: "keymap"|"settings"; snapshot: UiSnapshot | null; dirty: boolean; onNavigate: (p) => void }`.

- [ ] **Step 1: Write the failing test (i18n completeness)**

```ts
import { describe, it, expect } from "vitest";
import { readdirSync, readFileSync, statSync } from "node:fs";
import { join } from "node:path";
import { EN, t, setLang } from "../i18n";

function walk(dir: string, out: string[] = []): string[] {
  for (const f of readdirSync(dir)) { const p = join(dir, f); if (statSync(p).isDirectory()) walk(p, out); else if (/\.(ts|svelte)$/.test(f) && !p.includes("__tests__")) out.push(p); }
  return out;
}

describe("i18n", () => {
  it("has an English entry for every t(\"…\") literal in the sources", () => {
    const missing = new Set<string>();
    for (const file of walk(join(__dirname, "../.."))) {
      const src = readFileSync(file, "utf8");
      for (const m of src.matchAll(/\bt\("([^"\\]+)"\)/g)) if (!(m[1]! in EN)) missing.add(m[1]!);
    }
    expect([...missing]).toEqual([]);
  });
  it("falls back to Chinese", () => {
    setLang("en"); expect(t("键位")).toBe("Keymap"); expect(t("no such entry")).toBe("no such entry");
    setLang("zh"); expect(t("键位")).toBe("键位");
  });
});
```

- [ ] **Step 2: Run and confirm it fails** → FAIL.

- [ ] **Step 3: Implement i18n.ts (move the table from `ui/legacy/i18n.js` and add the new words)**

```ts
export const EN: Record<string, string> = {
  "键位": "Keymap", "设置": "Settings", "已连接": "Connected", "未连接": "Disconnected", "空闲中，已交还控制": "Idle, control handed back",
  "接收器在，本体关机": "Receiver present, key unit asleep", "电量": "Battery", "固件": "Firmware", "未保存": "Unsaved",
  "顶部按键": "Top key", "中间按键": "Middle key", "底部按键": "Bottom key", "旋钮按下": "Knob press", "右旋": "Turn right", "左旋": "Turn left",
  "单击": "Press", "双击": "Double", "长按": "Long press", "保持按住": "Hold", "短按一次": "Tap once", "连按": "Burst", "次": "×",
  "常用": "Common", "字母": "Letters", "功能键": "F keys", "数字键盘": "Keypad", "鼠标": "Mouse", "组合键": "Combo", "APP": "APP", "宏": "Macro", "光环": "Halo", "指针": "Pointer",
  "撤销更改": "Discard changes", "保存到本机": "Save locally", "已保存": "Saved", "透明继承": "Transparent", "不执行动作": "No action", "关闭手势": "Disable gesture",
  "本层背光": "Layer backlight", "编辑…": "Edit…", "跟随 Layer 0": "Follow Layer 0",
  "Vibe Key": "Vibe Key", "灯光": "Lighting", "麦克风": "Microphone", "电源": "Power", "光环转盘": "Halo wheel", "键位配置": "Keymap file", "通用": "General",
  "状态": "Status", "本体在线": "Key unit online", "本体离线": "Key unit offline", "空闲后交还控制": "Hand back when idle", "永不": "Never", "分钟": "min",
  "登录时启动": "Launch at login", "界面语言": "Language", "刷新状态": "Refresh", "灯光模式": "Light mode", "全灭": "Off", "全亮": "All on", "工作": "Work",
  "全亮亮度": "All-on brightness", "休眠 / 自动关机": "Sleep / auto power-off", "待机延时": "Standby delay", "收音": "Capture", "硬件降噪": "Noise reduction",
  "各灯效果在键位页按 Layer 设置": "Per-light effects are set per layer on the Keymap page", "当前文件": "Current file", "关于": "About",
  "第 1 期：设置页只读；写入项在后续计划中": "Phase 1: settings are read-only; writes come in later phases",
  "点击上方的手势，再从下面选一个键码": "Pick a gesture above, then a keycode below", "指针步长": "Pointer step", "像素": "px",
  "在本机构建里还没有的功能": "Not available in this build yet", "复杂动作": "Complex action", "无": "None",
  "宏（": "Macro (", "切换到": "Switch to", "动作库": "Library", "心跳": "heartbeats", "回显": "echoes",
};
let current: "zh" | "en" = "zh";
try { current = (localStorage.getItem("halokey.lang") as "zh" | "en") || (navigator.language.startsWith("zh") ? "zh" : "en"); } catch { /* jsdom or private browsing */ }
export const lang = () => current;
export const t = (zh: string) => (current === "en" ? EN[zh] ?? zh : zh);
export function setLang(l: "zh" | "en") {
  current = l;
  try { localStorage.setItem("halokey.lang", l); } catch { /* ignore */ }
  if (typeof window !== "undefined") window.dispatchEvent(new Event("halokey-lang"));
}
```

- [ ] **Step 4: TopBar, placeholder pages and App**

`ui/src/components/TopBar.svelte`:

```svelte
<script lang="ts">
  import { t } from "../lib/i18n";
  import type { UiSnapshot } from "../lib/tauri";
  let { page, snapshot, dirty, onNavigate }: { page: "keymap" | "settings"; snapshot: UiSnapshot | null; dirty: boolean; onNavigate: (p: "keymap" | "settings") => void } = $props();
  const status = $derived(!snapshot ? t("未连接") : !snapshot.connected ? t("未连接") : snapshot.paused ? t("空闲中，已交还控制") : snapshot.online === false ? t("接收器在，本体关机") : t("已连接"));
  const ok = $derived(!!snapshot?.connected && snapshot.online !== false && !snapshot.paused);
</script>

<header>
  <div class="logo">☰ HALOKEY</div>
  <nav>
    <button class:on={page === "keymap"} onclick={() => onNavigate("keymap")}>⌨ {t("键位")}{#if dirty}<i class="dot" title={t("未保存")}></i>{/if}</button>
    <button class:on={page === "settings"} onclick={() => onNavigate("settings")}>⚙ {t("设置")}</button>
  </nav>
  <div class="status">
    <div class:ok>● {status}</div>
    {#if snapshot?.battery}<div class="muted">🔋 {snapshot.battery[0] ?? "?"}% · {snapshot.battery[1]} mV</div>{/if}
  </div>
</header>

<style>
  header { display: flex; align-items: center; padding: 12px 22px; border-bottom: 1px solid var(--line); }
  .logo { font-weight: 700; letter-spacing: .12em; }
  nav { margin: 0 auto; display: flex; gap: 24px; }
  nav button { background: none; padding: 6px 2px; color: var(--muted); border-radius: 0; border-bottom: 2px solid transparent; position: relative; }
  nav button.on { color: var(--text); border-bottom-color: var(--accent); }
  .dot { position: absolute; top: 4px; right: -8px; width: 7px; height: 7px; border-radius: 50%; background: var(--accent); }
  .status { text-align: right; font-size: 13px; color: var(--muted); line-height: 1.3; }
  .status .ok { color: var(--ok); }
</style>
```

For now, put one line `<p>{t("在本机构建里还没有的功能")}</p>` in each of `ui/src/pages/Keymap.svelte` and `Settings.svelte` (replaced in Task 7 / Task 10).

`ui/src/App.svelte`:

```svelte
<script lang="ts">
  import { onMount } from "svelte";
  import TopBar from "./components/TopBar.svelte";
  import Keymap from "./pages/Keymap.svelte";
  import Settings from "./pages/Settings.svelte";
  import { api, subscribe, type UiSnapshot } from "./lib/tauri";
  import { initialDraft, loadSaved, type Draft } from "./model/draft";

  let page = $state<"keymap" | "settings">("keymap");
  let snapshot = $state<UiSnapshot | null>(null);
  let draft = $state<Draft>(initialDraft());
  let langTick = $state(0);

  async function refresh() {
    try { snapshot = await api.snapshot(); } catch (e) { console.error(e); }
    if (!draft.map && snapshot?.connected) try { draft = loadSaved(draft, await api.getKeymap()); } catch (e) { console.error(e); }
  }
  onMount(() => {
    refresh();
    const timer = setInterval(refresh, 2000);
    const relang = () => { langTick++; };
    window.addEventListener("halokey-lang", relang);
    let un: (() => void) | undefined;
    subscribe((e) => { if (e.kind === "connected") api.getKeymap().then((m) => { draft = loadSaved(draft, m); }); }).then((u) => { un = u; });
    return () => { clearInterval(timer); window.removeEventListener("halokey-lang", relang); un?.(); };
  });
</script>

{#key langTick}
  <TopBar {page} {snapshot} dirty={draft.dirty} onNavigate={(p) => (page = p)} />
  {#if page === "keymap"}
    <Keymap bind:draft {snapshot} />
  {:else}
    <Settings {snapshot} />
  {/if}
{/key}
```

- [ ] **Step 5: Run** `npm test && npm run check && npm run build`, then `cargo build -p halokey-app` and start it; confirm that the top bar shows the connection status and that the two tabs can be switched.
- [ ] **Step 6: Commit** `git add ui && git commit -m "feat(ui): top bar, page switching and i18n table"`.

---

### Task 7: Keymap page stage: Layer bar, device render, gesture cards

**Files:**
- Create: `ui/src/components/LayerBar.svelte`, `ui/src/components/DeviceView.svelte`, `ui/src/components/GestureCard.svelte`, `ui/src/components/KnobLabel.svelte`
- Modify: `ui/src/pages/Keymap.svelte`

**Interfaces:**
- `LayerBar` props: `{ layer: number; onSelect: (l: number) => void }`; leave a `<slot name="right">` on the right (for the backlight strip in phase 2).
- `DeviceView` props: `{ lights: ("off"|"solid"|"breathe")[]; selectedIndex: number | null; onPick: (index: number) => void }`; order of the four lights: key 1, key 2, key 3, knob.
- `GestureCard` props: `{ index: number; control: ControlActionMap; selected: Gesture | null; halos: Halo[]; onPick: (g: Gesture) => void; layer: number; override?: ControlActionMap }`; on a non-base layer, shows ▽ when `override` lacks the gesture or marks it as inherited.
- `KnobLabel` props: `{ index: 4 | 5; label: string; selected: boolean; onPick: () => void }`.
- `Keymap.svelte` props: `{ draft: Draft (bindable); snapshot: UiSnapshot | null }`.

- [ ] **Step 1: DeviceView.svelte (hand-drawn SVG)**

```svelte
<script lang="ts">
  let { lights, selectedIndex, onPick }: { lights: ("off" | "solid" | "breathe")[]; selectedIndex: number | null; onPick: (index: number) => void } = $props();
  const ring = (i: number) => lights[i] ?? "off";
</script>

<svg viewBox="0 0 120 300" width="118" height="295" class="device" role="img" aria-label="Vibe Key">
  <defs>
    <linearGradient id="body" x1="0" y1="0" x2="1" y2="0"><stop offset="0" stop-color="#f1efea"/><stop offset="1" stop-color="#d9d6d0"/></linearGradient>
    <radialGradient id="cap" cx=".4" cy=".35"><stop offset="0" stop-color="#ffffff"/><stop offset="1" stop-color="#cfccc6"/></radialGradient>
  </defs>
  <rect x="6" y="4" width="108" height="292" rx="24" fill="url(#body)" stroke="#c9c5bf"/>
  {#each [36, 44, 52, 60, 68, 76, 84] as x}<rect x={x} y="12" width="3" height="16" rx="1.5" fill="#8f8b85"/>{/each}
  <circle cx="60" cy="84" r="38" class="ring" data-mode={ring(3)} />
  <circle cx="60" cy="84" r="34" fill="url(#cap)" stroke="#bdb9b2" class="knob" class:sel={selectedIndex === 3} onclick={() => onPick(3)} role="button" tabindex="0" onkeydown={(e) => e.key === "Enter" && onPick(3)} />
  <rect x="24" y="130" width="72" height="156" rx="10" fill="#e4e1dc" stroke="#cdc9c3"/>
  {#each [0, 1, 2] as i}
    <circle cx="60" cy={158 + i * 50} r="23" class="ring" data-mode={ring(i)} />
    <circle cx="60" cy={158 + i * 50} r="20" fill="url(#cap)" stroke="#bdb9b2" class="btn" class:sel={selectedIndex === i} onclick={() => onPick(i)} role="button" tabindex="0" onkeydown={(e) => e.key === "Enter" && onPick(i)} />
    <text x="60" y={163 + i * 50} text-anchor="middle" font-size="14" fill="#6a6762">{["🎙", "✓", "✕"][i]}</text>
  {/each}
</svg>

<style>
  .device { display: block; margin: 0 auto; }
  .ring { fill: none; stroke: #e3e0db; stroke-width: 4; }
  .ring[data-mode="solid"] { stroke: var(--accent); }
  .ring[data-mode="breathe"] { stroke: var(--accent); animation: breathe 1.8s ease-in-out infinite; }
  .knob, .btn { cursor: pointer; }
  .knob.sel, .btn.sel { stroke: var(--accent); stroke-width: 3; }
  @keyframes breathe { 0%, 100% { opacity: .3; } 50% { opacity: 1; } }
</style>
```

- [ ] **Step 2: GestureCard.svelte and KnobLabel.svelte**

```svelte
<!-- GestureCard.svelte -->
<script lang="ts">
  import { t } from "../lib/i18n";
  import { actionLabel } from "../model/labels";
  import { effectivePress, effectiveDouble, effectiveLong, GESTURES, type ControlActionMap, type Gesture, type Halo } from "../model/keymap";
  let { index, control, selected, halos, onPick, layer, override }: { index: number; control: ControlActionMap; selected: Gesture | null; halos: Halo[]; onPick: (g: Gesture) => void; layer: number; override?: ControlActionMap } = $props();
  const inherited = (g: Gesture) => layer !== 0 && (!override || (override.inheritedGestures ?? []).includes(({ press: "press", double: "doublePress", long: "longPress" } as const)[g]));
  const text = (g: Gesture) => {
    if (inherited(g)) return "▽";
    const a = g === "press" ? effectivePress(control) : g === "double" ? effectiveDouble(control) : effectiveLong(control);
    if (g !== "press" && !a) return "⊠";
    return actionLabel(a, null, halos);
  };
  const names: Record<Gesture, string> = { press: "单击", double: "双击", long: "长按" };
</script>

<div class="card" class:sel={selected !== null}>
  {#each (index >= 4 ? ["press"] : GESTURES) as g}
    <button class="g" class:on={selected === g} onclick={() => onPick(g)}>
      <small>{t(names[g])}</small>
      <span class:mark={text(g) === "▽" || text(g) === "⊠"}>{text(g)}</span>
    </button>
  {/each}
</div>

<style>
  .card { background: var(--card); border-radius: var(--radius); padding: 10px 12px; display: flex; gap: 6px; border: 1px solid transparent; }
  .card.sel { border-color: #8a8a90; }
  .g { flex: 1; background: none; padding: 8px 4px; border-radius: 8px; display: flex; flex-direction: column; gap: 4px; align-items: center; }
  .g.on { background: var(--card-on); }
  .g small { color: var(--muted); font-size: 12px; }
  .g span { font-size: 13px; max-width: 110px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .g .mark { color: var(--muted); border: 1.5px solid var(--muted); border-radius: 4px; padding: 0 5px; font-size: 11px; }
</style>
```

```svelte
<!-- KnobLabel.svelte -->
<script lang="ts">
  import { t } from "../lib/i18n";
  let { index, label, selected, onPick }: { index: 4 | 5; label: string; selected: boolean; onPick: () => void } = $props();
</script>
<button class="knob" class:on={selected} onclick={onPick}>
  {#if index === 5}<i>↺</i>{/if}
  <span><small>{t(index === 4 ? "右旋" : "左旋")}</small>{label}</span>
  {#if index === 4}<i>↻</i>{/if}
</button>
<style>
  .knob { background: var(--card); border-radius: 8px; padding: 6px 10px; display: flex; align-items: center; gap: 8px; border: 1px solid transparent; }
  .knob.on { border-color: var(--accent); }
  .knob i { width: 30px; height: 30px; border-radius: 50%; border: 1.5px solid var(--muted); display: inline-flex; align-items: center; justify-content: center; font-style: normal; }
  .knob small { display: block; color: var(--muted); font-size: 12px; text-align: left; }
</style>
```

- [ ] **Step 3: LayerBar.svelte**

```svelte
<script lang="ts">
  import type { Snippet } from "svelte";
  let { layer, onSelect, right }: { layer: number; onSelect: (l: number) => void; right?: Snippet } = $props();
</script>
<div class="bar">
  <span class="muted">Layer</span>
  <div class="seg">{#each [0, 1, 2, 3] as l}<button class:on={layer === l} onclick={() => onSelect(l)}>{l}</button>{/each}</div>
  <div class="right">{@render right?.()}</div>
</div>
<style>
  .bar { display: flex; align-items: center; gap: 14px; padding: 12px 22px; }
  .muted { color: var(--muted); font-size: 13px; }
  .seg { display: inline-flex; background: var(--card); border-radius: 8px; padding: 3px; gap: 2px; }
  .seg button { padding: 5px 14px; background: none; font-family: var(--mono); }
  .seg button.on { background: var(--card-on); }
  .right { margin-left: auto; }
</style>
```

- [ ] **Step 4: Keymap.svelte stage (the palette is wired in during Task 8)**

```svelte
<script lang="ts">
  import LayerBar from "../components/LayerBar.svelte";
  import DeviceView from "../components/DeviceView.svelte";
  import GestureCard from "../components/GestureCard.svelte";
  import KnobLabel from "../components/KnobLabel.svelte";
  import { t } from "../lib/i18n";
  import type { UiSnapshot } from "../lib/tauri";
  import { actionLabel, CONTROL_NAMES } from "../model/labels";
  import { effectivePress, type Gesture } from "../model/keymap";
  import { controlAt, resolvedControl, select, type Draft } from "../model/draft";

  let { draft = $bindable(), snapshot }: { draft: Draft; snapshot: UiSnapshot | null } = $props();
  const map = $derived(draft.map);
  const sel = $derived(draft.selection);
  const halos = $derived(map?.halos ?? []);
  const ctl = (i: number) => resolvedControl(map!, sel.layer, i);
  const pick = (index: number, gesture: Gesture) => { draft = select(draft, { layer: sel.layer, index, gesture }); };
  const lights = $derived(["off", "off", "off", "off"] as ("off" | "solid" | "breathe")[]); // phase 2 connects this layer's backlight
</script>

{#if !map}
  <p class="empty">{t("未连接")}</p>
{:else}
  <LayerBar layer={sel.layer} onSelect={(l) => { draft = select(draft, { ...sel, layer: l }); }} />
  <section class="stage">
    <div class="side left">
      <div class="name">⟳ {t(CONTROL_NAMES[3])}</div>
      <GestureCard index={3} control={ctl(3)} selected={sel.index === 3 ? sel.gesture : null} {halos} layer={sel.layer} override={controlAt(map, sel.layer, 3)} onPick={(g) => pick(3, g)} />
      <div class="knobs"><KnobLabel index={5} label={actionLabel(effectivePress(ctl(5)), null, halos)} selected={sel.index === 5} onPick={() => pick(5, "press")} /></div>
    </div>
    <DeviceView {lights} selectedIndex={sel.index < 4 ? sel.index : null} onPick={(i) => pick(i, "press")} />
    <div class="side right">
      <div class="knobs end"><KnobLabel index={4} label={actionLabel(effectivePress(ctl(4)), null, halos)} selected={sel.index === 4} onPick={() => pick(4, "press")} /></div>
      {#each [0, 1, 2] as i}
        <GestureCard index={i} control={ctl(i)} selected={sel.index === i ? sel.gesture : null} {halos} layer={sel.layer} override={controlAt(map, sel.layer, i)} onPick={(g) => pick(i, g)} />
      {/each}
    </div>
  </section>
{/if}

<style>
  .empty { padding: 40px; color: var(--muted); text-align: center; }
  .stage { display: grid; grid-template-columns: 1fr 150px 1fr; gap: 18px; padding: 4px 40px 18px; align-items: center; }
  .side { display: flex; flex-direction: column; gap: 12px; justify-content: center; }
  .name { color: var(--muted); font-size: 14px; }
  .knobs { display: flex; } .knobs.end { justify-content: flex-end; }
</style>
```

- [ ] **Step 5: Run** `npm run check && npm run build`, `cargo build -p halokey-app`, and start it: switching Layers works, clicking a card / the device image / a knob label highlights it, and the text on each card matches the content of `docs/examples/halo-menu.json`.
- [ ] **Step 6: Commit** `git add ui && git commit -m "feat(ui): keymap stage with layer bar, device view and gesture cards"`.

---

### Task 8: Keycode palette and assignment

**Files:**
- Create: `ui/src/components/Palette.svelte`, `ui/src/components/KeyGrid.svelte`, `ui/src/components/OutputModeSegment.svelte`
- Modify: `ui/src/pages/Keymap.svelte`

**Interfaces:**
- `Palette` props: `{ draft: Draft (bindable); halos: Halo[]; apps: NamedHostAction[]; macros: NamedHostAction[] }`; internally uses the reducer from Task 4 to write back to `draft`.
- `KeyGrid` props: `{ keycaps: Keycap[]; current: KeyEntry[] | null; showTransparent: boolean; onPick: (entries: KeyEntry[]) => void; onClear: () => void; onTransparent: () => void }`.
- `OutputModeSegment` props: `{ behavior: Behavior; count: number; allowHold: boolean; onBehavior: (b) => void; onCount: (n) => void }`.

- [ ] **Step 1: OutputModeSegment.svelte**

```svelte
<script lang="ts">
  import { t } from "../lib/i18n";
  import type { Behavior } from "../model/keymap";
  let { behavior, count, allowHold, onBehavior, onCount }: { behavior: Behavior; count: number; allowHold: boolean; onBehavior: (b: Behavior) => void; onCount: (n: number) => void } = $props();
</script>
<div class="seg">
  {#if allowHold}<button class:on={behavior === "hold"} onclick={() => onBehavior("hold")}>{t("保持按住")}</button>{/if}
  <button class:on={behavior === "tap"} onclick={() => onBehavior("tap")}>{t("短按一次")}</button>
  <button class:on={behavior === "burst"} onclick={() => onBehavior("burst")}>{t("连按")}</button>
  {#if behavior === "burst"}
    <span class="count"><button onclick={() => onCount(count - 1)}>−</button>{count} {t("次")}<button onclick={() => onCount(count + 1)}>+</button></span>
  {/if}
</div>
<style>
  .seg { display: inline-flex; background: var(--card); border-radius: 8px; padding: 3px; gap: 2px; align-items: center; }
  .seg > button { background: none; padding: 5px 12px; font-size: 13px; }
  .seg > button.on { background: var(--accent); color: var(--accent-text); }
  .count { display: inline-flex; align-items: center; gap: 6px; padding: 0 6px; font-family: var(--mono); font-size: 13px; }
  .count button { padding: 2px 8px; }
</style>
```

- [ ] **Step 2: KeyGrid.svelte**

```svelte
<script lang="ts">
  import type { Keycap } from "../model/codes";
  import type { KeyEntry } from "../model/keymap";
  let { keycaps, current, showTransparent, onPick, onClear, onTransparent }: { keycaps: Keycap[]; current: KeyEntry[] | null; showTransparent: boolean; onPick: (entries: KeyEntry[]) => void; onClear: () => void; onTransparent: () => void } = $props();
  const isOn = (k: Keycap) => !!current && current.length === 1 && current[0]!.type === k.entry.type && current[0]!.code === k.entry.code;
</script>
<div class="grid">
  {#if showTransparent}<button class="special" title="透明继承" onclick={onTransparent}>▽</button>{/if}
  <button class="special" title="不执行动作 / 关闭手势" onclick={onClear}>⊠</button>
  {#each keycaps as k}<button class:on={isOn(k)} onclick={() => onPick([k.entry])}>{k.label}</button>{/each}
</div>
<style>
  .grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(78px, 1fr)); gap: 8px; }
  .grid button { height: 44px; background: var(--card); font-size: 13px; line-height: 1.15; padding: 4px; }
  .grid button.on { background: var(--accent); color: var(--accent-text); }
  .grid .special { color: var(--muted); }
</style>
```

- [ ] **Step 3: Palette.svelte**

```svelte
<script lang="ts">
  import { t } from "../lib/i18n";
  import KeyGrid from "./KeyGrid.svelte";
  import OutputModeSegment from "./OutputModeSegment.svelte";
  import { CATEGORIES, type CategoryId } from "../model/codes";
  import { CONTROL_NAMES } from "../model/labels";
  import { isRotation, type Behavior, type Halo, type KeyEntry, type NamedHostAction } from "../model/keymap";
  import { assignAction, assignEntries, clearGesture, resolvedControl, setBehavior, setTapCount, setTransparent, type Draft } from "../model/draft";

  let { draft = $bindable(), halos, apps, macros }: { draft: Draft; halos: Halo[]; apps: NamedHostAction[]; macros: NamedHostAction[] } = $props();
  let category = $state<CategoryId>("common");
  let step = $state(20);
  const sel = $derived(draft.selection);
  const control = $derived(draft.map ? resolvedControl(draft.map, sel.layer, sel.index) : null);
  const gestureName: Record<string, string> = { press: "单击", double: "双击", long: "长按" };
  const current = $derived<KeyEntry[] | null>(!control ? null : sel.gesture === "press" ? (control.pressAction ? null : control.press) : sel.gesture === "double" ? (control.doublePressAction ? null : control.doublePress ?? null) : (control.longPressAction ? null : control.longPress ?? null));
  const behavior = $derived<Behavior>(!control ? "hold" : sel.gesture === "press" ? control.pressBehavior ?? "hold" : sel.gesture === "double" ? control.doublePressBehavior ?? "tap" : control.longPressBehavior ?? "hold");
  const count = $derived(!control ? 2 : sel.gesture === "press" ? control.pressTapCount ?? 2 : sel.gesture === "double" ? control.doublePressTapCount ?? 2 : control.longPressTapCount ?? 2);
  const rotation = $derived(isRotation(sel.index));
  const cat = $derived(CATEGORIES.find((c) => c.id === category)!);
  const layerAllowed = $derived(!rotation && sel.gesture !== "double");
  const pointer = (dx: number, dy: number) => { draft = assignAction(draft, { pointerMove: { _0: { dx, dy } } }); };
</script>

<section class="panel">
  <nav class="cats">
    {#each CATEGORIES as c, i}
      {#if i === 5}<hr>{/if}
      <button class:on={category === c.id} disabled={c.id === "layer" && !layerAllowed} onclick={() => (category = c.id)}>{t(c.name)}</button>
    {/each}
  </nav>
  <div class="pal">
    <div class="head">
      <span class="crumb">{t(CONTROL_NAMES[sel.index] ?? "")} › {t(gestureName[sel.gesture] ?? "")}</span>
      <div class="mode"><OutputModeSegment {behavior} {count} allowHold={!rotation && sel.gesture !== "double"} onBehavior={(b) => (draft = setBehavior(draft, b))} onCount={(n) => (draft = setTapCount(draft, n))} /></div>
    </div>
    {#if cat.keycaps}
      <KeyGrid keycaps={cat.keycaps} {current} showTransparent={sel.layer !== 0} onPick={(e) => (draft = assignEntries(draft, e))} onClear={() => (draft = clearGesture(draft))} onTransparent={() => (draft = setTransparent(draft))} />
    {:else if category === "layer"}
      <div class="cards">
        {#if sel.layer !== 0}<button class="special" onclick={() => (draft = setTransparent(draft))}>▽</button>{/if}
        <button class="special" onclick={() => (draft = clearGesture(draft))}>⊠</button>
        {#each [1, 2, 3] as l}<button onclick={() => (draft = assignAction(draft, { momentaryLayer: { _0: l } }))}>MO({l})</button>{/each}
      </div>
    {:else if category === "pointer"}
      <div class="cards">
        <button onclick={() => pointer(0, -step)}>↑</button><button onclick={() => pointer(0, step)}>↓</button>
        <button onclick={() => pointer(-step, 0)}>←</button><button onclick={() => pointer(step, 0)}>→</button>
        <label>{t("指针步长")} <input type="number" min="1" max="1000" bind:value={step}> {t("像素")}</label>
      </div>
    {:else if category === "halo"}
      <div class="cards">
        {#each halos as h, i}<button class="item" onclick={() => (draft = assignAction(draft, { halo: { _0: h.id } }))}><small>◎ H{i}</small>{h.name}</button>{/each}
        {#if !halos.length}<span class="muted">{t("在本机构建里还没有的功能")}</span>{/if}
      </div>
    {:else if category === "app" || category === "macro"}
      <div class="cards">
        {#each (category === "app" ? apps : macros) as item}<button class="item" onclick={() => (draft = assignAction(draft, { library: { _0: item.id } }))}><small>{category === "app" ? "A" : "M"}{item.slot}</small>{item.name}</button>{/each}
        <span class="muted">{t("在本机构建里还没有的功能")}</span>
      </div>
    {:else}
      <span class="muted">{t("在本机构建里还没有的功能")}</span>
    {/if}
  </div>
</section>

<style>
  .panel { display: grid; grid-template-columns: 150px 1fr; border-top: 1px solid var(--line); min-height: 280px; }
  .cats { padding: 14px 12px; display: flex; flex-direction: column; gap: 2px; border-right: 1px solid var(--line); }
  .cats button { text-align: left; background: none; padding: 7px 10px; color: #c9c9ce; }
  .cats button.on { background: var(--card-on); color: var(--text); }
  .cats hr { border: 0; border-top: 1px solid var(--line); margin: 8px 0; }
  .pal { padding: 14px 18px; }
  .head { display: flex; align-items: center; gap: 10px; margin-bottom: 12px; }
  .crumb { font-size: 15px; }
  .mode { margin-left: auto; }
  .cards { display: flex; flex-wrap: wrap; gap: 10px; align-items: center; }
  .cards button { min-width: 86px; height: 44px; }
  .cards .item { display: flex; flex-direction: column; align-items: center; gap: 2px; width: 150px; height: 60px; }
  .cards .item small { color: var(--muted); font-family: var(--mono); font-size: 11px; }
  .cards .special { color: var(--muted); }
  .muted { color: var(--muted); font-size: 13px; }
</style>
```

- [ ] **Step 4: Wire into Keymap.svelte**

After the stage's `</section>` add:

```svelte
  <Palette bind:draft {halos} apps={(map.actionLibrary ?? []).filter((a) => "application" in a.action)} macros={(map.actionLibrary ?? []).filter((a) => "macro" in a.action)} />
```

and `import Palette from "../components/Palette.svelte";`.

- [ ] **Step 5: Run** `npm run check && npm test && npm run build`, and start the app: select "Top key › Press" and click `Enter`: the card immediately shows Enter and the unsaved dot appears in the top bar; rotation gestures show only the single press, and the hold button for combos / Layer is disabled according to the rules; the pointer category can assign a step.
- [ ] **Step 6: Commit** `git add ui && git commit -m "feat(ui): palette with keycap grid, layer, pointer and output modes"`.

---

### Task 9: Save / discard + Rust `validate_keymap` + `activeLayers`

**Files:**
- Create: `ui/src/components/BottomBar.svelte`
- Modify: `ui/src/pages/Keymap.svelte`, `apps/halokey/src/main.rs`, `crates/runtime/src/lib.rs`
- Test: no new tests in `crates/runtime` (`active_layers` is covered by existing host tests); on the frontend `ui/src/lib/__tests__/tauri.test.ts` already covers the mock validation.

**Interfaces:**
- Rust command `validate_keymap(keymap: serde_json::Value) -> Result<(), String>`: only calls `HostKeymap::from_json` and does not write the file.
- `Snapshot.active_layers: Vec<u8>`; `UiSnapshot.active_layers` (serde camelCase → `activeLayers`).
- `BottomBar` props: `{ dirty: boolean; saving: boolean; message: string; error: boolean; onSave: () => void; onRevert: () => void }`.

- [ ] **Step 1: Rust: validate_keymap and active_layers**

`crates/runtime/src/lib.rs`: add the field `pub active_layers: Vec<u8>,` to `Snapshot` (the `Default` derive fills in an empty vector automatically); `apply()` has two early `return`s (empty transitions, no injector), so insert this after the line `(self.on_event)(Event::Transitions(transitions.clone()));` and before `let Some(mut injector)`:

```rust
        let layers = self.router.active_layers();
        self.update(|s| s.active_layers = layers);
```

If `Snapshot` does not derive `Default` but is initialized by hand, add `active_layers: Vec::new()` there.

`apps/halokey/src/main.rs`: add `active_layers: Vec<u8>` to `UiSnapshot`, and `active_layers: s.active_layers,` in `from`; add a new command and register it in `generate_handler!`:

```rust
/// Validate only, do not save; lets the interface show errors in real time.
#[tauri::command]
fn validate_keymap(keymap: serde_json::Value) -> Result<(), String> {
    let bytes = serde_json::to_vec(&keymap).map_err(|e| e.to_string())?;
    HostKeymap::from_json(&bytes).map(|_| ()).map_err(|e| e.to_string())
}
```

Run: `cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace` → green.

- [ ] **Step 2: BottomBar.svelte**

```svelte
<script lang="ts">
  import { t } from "../lib/i18n";
  let { dirty, saving, message, error, onSave, onRevert }: { dirty: boolean; saving: boolean; message: string; error: boolean; onSave: () => void; onRevert: () => void } = $props();
</script>
<footer>
  <span class="msg" class:error>{message}</span>
  <button disabled={!dirty || saving} onclick={onRevert}>{t("撤销更改")}</button>
  <button class="primary" disabled={!dirty || saving} onclick={onSave}>{t("保存到本机")}</button>
</footer>
<style>
  footer { display: flex; justify-content: flex-end; align-items: center; gap: 10px; padding: 12px 22px; border-top: 1px solid var(--line); position: sticky; bottom: 0; background: var(--bg); }
  .msg { margin-right: auto; color: var(--muted); font-size: 13px; }
  .msg.error { color: var(--bad); }
</style>
```

- [ ] **Step 3: Wire saving into Keymap.svelte**

```svelte
  import BottomBar from "../components/BottomBar.svelte";
  import { api } from "../lib/tauri";
  import { markSaved, revert } from "../model/draft";
  let saving = $state(false); let message = $state(""); let error = $state(false);
  async function save() {
    if (!draft.map) return;
    saving = true; error = false; message = "";
    try { await api.validateKeymap(draft.map); await api.saveKeymap(draft.map); draft = markSaved(draft); message = t("已保存"); }
    catch (e) { error = true; message = String(e); }
    finally { saving = false; }
  }
```

At the end of the template: `<BottomBar dirty={draft.dirty} {saving} {message} {error} onSave={save} onRevert={() => { draft = revert(draft); message = ""; }} />`.

- [ ] **Step 4: Verify on hardware**

Start the app: change the single press of key 1 to `Tab` → save → pressing key 1 types Tab; setting a wrong output mode for a rotation is impossible (the button is disabled), and the Rust error is only triggered by manually changing `doublePressBehavior` to `hold` in the JSON and importing it (phase 5); here it is enough to test the reject path of `validateKeymap` with the mock. Click save after unplugging the receiver: the bottom bar shows "Saved", and the new keymap takes effect after plugging it back in.

- [ ] **Step 5: Commit** `git add -A && git commit -m "feat(ui,app,runtime): save and revert with Rust-side validation; expose active layers"`.

---

### Task 10: Settings page (read-only + the three existing writable items)

**Files:**
- Modify: `ui/src/pages/Settings.svelte`

**Interfaces:** Uses `api.deviceInfo / powerInfo / getSettings / setIdleMinutes / getAutostart / setAutostart`, and `setLang`.

- [ ] **Step 1: Implement**

```svelte
<script lang="ts">
  import { onMount } from "svelte";
  import { t, lang, setLang } from "../lib/i18n";
  import { api, type UiSnapshot, type UiDeviceInfo, type UiPower } from "../lib/tauri";
  let { snapshot }: { snapshot: UiSnapshot | null } = $props();
  let info = $state<UiDeviceInfo | null>(null);
  let power = $state<UiPower | null>(null);
  let idle = $state(5);
  let autostart = $state(false);
  let note = $state("");
  const IDLE = [0, 1, 5, 10, 15, 30, 60];
  const modeName = ["全灭", "全亮", "工作"];
  async function load() {
    try { [info, power] = await Promise.all([api.deviceInfo(), api.powerInfo()]); } catch (e) { note = String(e); }
    try { idle = (await api.getSettings()).idleMinutes; autostart = await api.getAutostart(); } catch { /* mock */ }
  }
  onMount(load);
  const sleepText = (s: number | null) => s == null ? "—" : s === 0 ? t("永不") : `${s / 3600} h`;
</script>

<div class="page">
  <div class="ph"><h2>{t("设置")}</h2><label class="lang">🌐 {t("界面语言")} <select value={lang()} onchange={(e) => setLang((e.target as HTMLSelectElement).value as "zh" | "en")}><option value="zh">简体中文</option><option value="en">English</option></select></label></div>
  <p class="muted">{t("第 1 期：设置页只读；写入项在后续计划中")}</p>

  <section class="card">
    <h3>{t("Vibe Key")} <span class="r"><button onclick={load}>{t("刷新状态")}</button></span></h3>
    <div class="row"><span class="k">{t("状态")}</span><span class="v">{snapshot?.connected ? "● " + (snapshot.online === false ? t("本体离线") : t("本体在线")) : "○ " + t("未连接")}{#if snapshot?.battery} · 🔋 {snapshot.battery[0] ?? "?"}% · {snapshot.battery[1]} mV{/if}</span><span class="h">{t("心跳")} {snapshot?.heartbeats ?? 0} · {t("回显")} {snapshot?.echoes ?? 0}</span></div>
    <div class="row"><span class="k">{t("固件")}</span><span class="v mono">{info?.firmware ?? "—"} / {info?.dongleFirmware ?? "—"}</span></div>
    <div class="row"><span class="k">{t("空闲后交还控制")}</span><span class="v"><select value={idle} onchange={async (e) => { idle = Number((e.target as HTMLSelectElement).value); await api.setIdleMinutes(idle); }}>{#each IDLE as m}<option value={m}>{m === 0 ? t("永不") : `${m} ${t("分钟")}`}</option>{/each}</select></span></div>
  </section>

  <div class="two">
    <section class="card">
      <h3>{t("灯光")}</h3>
      <div class="row"><span class="k">{t("灯光模式")}</span><span class="v">{info?.lighting ? t(modeName[info.lighting.mode] ?? "—") : "—"}</span></div>
      <div class="row"><span class="k">{t("全亮亮度")}</span><span class="v mono">{info?.lighting?.brightness ?? "—"} / 20</span></div>
      <div class="row"><span class="k"></span><span class="v muted">{t("各灯效果在键位页按 Layer 设置")}</span></div>
    </section>
    <section class="card">
      <h3>{t("麦克风")}</h3>
      <div class="row"><span class="k">{t("收音")}</span><span class="v">{power?.micEnabled == null ? "—" : power.micEnabled ? "✓" : "✕"}</span></div>
      <div class="row"><span class="k">{t("硬件降噪")}</span><span class="v">{power?.noiseReduction == null ? "—" : power.noiseReduction ? "✓" : "✕"}</span></div>
    </section>
  </div>

  <div class="two">
    <section class="card">
      <h3>{t("电源")}</h3>
      <div class="row"><span class="k">{t("休眠 / 自动关机")}</span><span class="v">{sleepText(power?.sleepDelay ?? null)}</span></div>
      <div class="row"><span class="k">{t("待机延时")}</span><span class="v mono">{power?.standbyDelay ?? "—"} s</span></div>
    </section>
    <section class="card">
      <h3>{t("通用")}</h3>
      <div class="row"><span class="k">{t("登录时启动")}</span><span class="v"><input type="checkbox" bind:checked={autostart} onchange={async () => { try { autostart = await api.setAutostart(autostart); } catch (e) { note = String(e); } }}></span></div>
      <div class="row"><span class="k">{t("当前文件")}</span><span class="v mono">{snapshot?.configPath ?? "—"}</span></div>
      <div class="row"><span class="k">{t("关于")}</span><span class="v mono">halokey 0.0.1</span></div>
    </section>
  </div>
  {#if note}<p class="bad">{note}</p>{/if}
</div>

<style>
  .page { padding: 18px 22px; display: flex; flex-direction: column; gap: 14px; }
  .ph { display: flex; align-items: center; } .ph h2 { margin: 0; font-size: 18px; } .lang { margin-left: auto; color: var(--muted); }
  .card { background: var(--panel); border-radius: 12px; padding: 14px 18px; }
  .card h3 { margin: 0 0 10px; font-size: 14px; display: flex; align-items: center; } .card h3 .r { margin-left: auto; }
  .row { display: flex; align-items: center; gap: 14px; padding: 8px 0; border-top: 1px solid var(--line); }
  .row:first-of-type { border-top: 0; }
  .k { width: 140px; color: #c9c9ce; } .v { display: flex; align-items: center; gap: 10px; flex: 1; } .h { color: var(--muted); font-size: 12.5px; margin-left: auto; }
  .two { display: grid; grid-template-columns: 1fr 1fr; gap: 14px; }
  .mono { font-family: var(--mono); font-size: 12.5px; }
  .muted { color: var(--muted); font-size: 13px; } .bad { color: var(--bad); }
</style>
```

`t("心跳")` / `t("回显")` are already in the `EN` table from Task 6; if more strings are added, the scan test from Task 6 will point out the missing one.

- [ ] **Step 2: Run** `npm test && npm run check && npm run build`, and start the app: the settings page shows the firmware, lighting mode and power values; after changing the idle minutes `~/.config/halokey/settings.json` is updated; after switching to English both pages are in English.
- [ ] **Step 3: Commit** `git add ui && git commit -m "feat(ui): read-only settings page with idle, autostart and language"`.

---

### Task 11: Clean up the old frontend, CI, documentation

**Files:**
- Delete: `ui/legacy/`
- Modify: `README.md`, `README.zh.md` (add the prerequisite `cd ui && npm install` to the "Try it now" section; interface screenshots follow in the next phase), `docs/01-architecture.md` + `.zh.md` (append "Phase 1 frontend rewrite done: Svelte 5 + Vite" to milestone 3), `AGENTS.md` §3 tech stack gains a line for the frontend.

- [ ] **Step 1: Delete and update the documentation**

```bash
git rm -r ui/legacy
```

Add one line before `cargo run -p halokey-app` in both README versions, English: `cd ui && npm install && cd ..   # once; the Tauri build runs the Vite build itself`, Chinese: `cd ui && npm install && cd ..   # 只需一次；Tauri 构建会自己跑 Vite`.

- [ ] **Step 2: Full check**

Run: `python3 tools/check_docs.py && cd ui && npm test && npm run check && npm run build && cd .. && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace && cargo build --workspace`
Expected: all green.

- [ ] **Step 3: Hardware acceptance checklist (go through it item by item on this machine and record it in the commit message)**

1. Tray icon → the settings window opens, and the connection status and battery level in the top bar are correct.
2. Keymap page: switch between the four layers; clicking a key / the knob on the device image, a card or a knob label selects it; the card text matches the JSON.
3. Change the single press of key 2 to `Tab`, save, and pressing key 2 types Tab; discarding restores it.
4. On Layer 1, assign `Esc` to the long press of key 3: the card shows ▽ / the concrete value correctly; after saving, an override record appears in `layers` in the JSON; holding the MO key and then long-pressing key 3 (MO(1) must first be configured on Layer 0) outputs Esc.
5. Pointer category: assign →20 to turning the knob right, save, and turning the knob moves the pointer right.
6. Halo category: assign H0 to the knob press, save, and pressing the knob brings up the bubble wheel, where you can choose and confirm.
7. Settings page: the firmware, lighting mode, power and microphone values match `halokey status` / the device information; changing the idle minutes takes effect; switching to English leaves nothing untranslated.
8. Unplug and replug the receiver: the top bar status changes; after reconnecting, the keymap is not overwritten over the draft (first change a key without saving, then unplug and replug).
9. CI: green on all three platforms after pushing.

- [ ] **Step 4: Commit and push**

```bash
git add -A && git commit -m "chore(ui): remove the legacy settings page; phase 1 of the redesign complete

Co-Authored-By: Claude Fable 5.1 <noreply@anthropic.com>" && git push origin main
```

---

## Self-check record

- Spec coverage: §2 tech stack (Task 1), §3 information architecture and top bar (Task 6), §4.1 Layer bar (Task 7; the backlight strip is left for phase 2), §4.2 device image (Task 7), §4.3 cards (Task 7), §4.4 palette (Task 8; combo recording and the editors for creating APPs / macros / halos belong to phases 3–4, and this phase only does "choose an existing item"), §4.5 save and discard (Task 9), §6 read-only settings page (Task 10), §8 `validate_keymap` and `activeLayers` (Task 9), §11 cleanup (Task 11).
- Type consistency: `Draft` / `Selection` / `Gesture` / `Behavior` have the same names in Tasks 2, 4, 7, 8; `api.validateKeymap` / `saveKeymap` have the same names in Tasks 5, 9; `UiSnapshot.activeLayers` in Tasks 5, 9 corresponds to Rust's `active_layers`.
- Filled in after execution (2026-10-17): three defects of this plan were corrected during implementation and must not be carried into later phases — (1) the README line in Task 11 is wrong: the debug build `cargo run` loads the Vite dev server, so `npm run dev` has to be started first, and only `cargo tauri build` runs Vite by itself; (2) the `labels.ts` templates in Task 2 do not go through `t()`, so the card content was all Chinese in the English interface; (3) `devCsp: null` is a no-op in Tauri 2.12. Two more facts only came to light during implementation: Tauri commands that wait for a device reply must be `async fn` and must not hold the service lock while waiting, otherwise the main thread freezes; cargo does not recompile when only the frontend changes, so `build.rs` now has `rerun-if-changed=../../ui/dist`.
- The five Review Focus items are covered by Task 2 (round trip of unknown actions), Task 4 (no overwrite when dirty), Tasks 4 + 8 (rotation restrictions), Task 9 (saving while disconnected) and Task 6 (i18n scan), respectively.
