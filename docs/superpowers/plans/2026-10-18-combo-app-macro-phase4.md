# Combo recording, APP editor, macro editor · Phase 4 implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Turn the three palette categories "Combo / APP / Macro" from placeholders into working features: record a combo from the real keyboard; maintain the apps (which can be picked from the current window list) and macros (three kinds of steps, APP / wait / combo, recordable) in the action library; assignment to gestures still uses the existing `library` reference.

**Architecture:** The action library is `actionLibrary[]` in the keymap file (`NamedHostAction { id: UUID, name, slot 0–15, action: application | macro }`), and all editing goes through the draft reducer. Combo recording is purely frontend: a `KeyboardEvent.code → HID usage` lookup table, with modifiers using `0xE0–0xE7`. The window list comes from a new Rust command `list_windows`, which uses X11 EWMH to read `_NET_CLIENT_LIST` + `WM_CLASS` + `_NET_WM_NAME` + `_NET_WM_PID` (reusing the connection code of `crates/wm`); off Linux it returns an empty list and the reason. The APP editor is a dialog on the keymap page, and the macro editor is a full page (built like the halo editor).

**Tech Stack:** Svelte 5 + TypeScript + vitest (`ui/`), Rust (`crates/wm`, `apps/halokey`; x11rb is already a dependency of wm).

**Spec:** `docs/superpowers/specs/2026-10-17-settings-ui-redesign-design.md` §4.4 (the combo / APP / macro parts), §8 `list_windows`, §12 phase 4.

## Global Constraints

- The action library rules do not change (Rust `NamedHostAction::validate`): name 1–80 characters, `slot` 0–15, `id` must be a UUID (8-4-4-4-12), the action can only be `application` or `macro`; an application name is ≤ 200 characters and at least one of `bundleIdentifier` / `path` is non-empty; a macro has 1–32 steps, `delay` 0.05–10 seconds; keyboard entries go through `validate_entries` (for the keycode table see `isAllowedKeyboardCode`). The frontend editors first show readable messages based on the same rules, and Rust validation is the last gate.
- On Linux, `ApplicationTarget.bundleIdentifier` = the class or instance of WM_CLASS (case-insensitive), `path` = the executable path, and `name` is only for display (see the header of `crates/wm/src/lib.rs`).
- Combo: at most 4 modifiers + 1 main key; entry order = modifiers first (ascending by `0xE0..0xE7`), main key last, consistent with `press_order`.
- The category order and palette layout do not change; the combo category is available in both gesture mode and action mode (reused by the halo / macro editors); in action mode the APP / macro categories produce inline actions (decided in phase 3).
- All new strings go through `t()` and into the English table; the i18n scan test blocks Chinese literals in `.svelte` templates.
- At the end of every task: `npm test`, `npm run check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` and `python3 tools/check_docs.py` are all green; commits are in English, ending with `Co-Authored-By: Claude Fable 5.1 <noreply@anthropic.com>`.
- Add no dependencies (`crypto.randomUUID()` is a built-in API available in both WebKitGTK and Node 22).
- Development: `cd ui && npm run dev` (5177) + `cargo run -p halokey-app --no-default-features`; release: `cargo build --release -p halokey-app` after `npm run build`.

## Review Focus

1. **Pressing an unknown key while recording (IME composition keys, media keys, `Unidentified`)**: `null` must not be written into the entries, and the recorder must say "That key is not supported". → Task 1 test that `usageFromCode` returns `null` + the Task 3 recorder ignores it and shows the message.
2. **Deleting an APP / macro referenced by a gesture**: the file must not end up in a state that Rust rejects (`MissingLibraryAction`). → Task 2 `deleteLibraryItem` returns the reference list and refuses.
3. **"Add" when there are already 16 actions of the same kind (slots 0–15 used up)**: show a message; slot 16 must not be generated. → Task 2 test that `nextSlot` returns `null` + messages in the Task 5/6 editors.
4. **The window list is unavailable (Wayland, no X connection)**: the APP editor can still be filled in by hand; show the reason but no error popup. → Task 4 Rust returns `{ windows: [], error }`, and a Task 5 test checks that the editor can still save when the mock returns an error.
5. **Keys injected by the device itself are recorded in macro recording mode** (pressing a device key while the halokey window has focus means the injected keys are captured by the recorder): while recording, show the hint "keys injected by the device are captured during recording", and offer "Remove last step". → Task 6 test of the recorder text (they cannot be told apart functionally, so a hint is all that is possible).

---

## File structure

```
ui/src/model/hidcodes.ts              KeyboardEvent.code → HID usage; modifier set; usageFromCode
ui/src/model/__tests__/hidcodes.test.ts
ui/src/model/draft.ts                 newUuid / nextSlot / upsertLibraryItem / deleteLibraryItem / libraryReferences
ui/src/model/__tests__/draft.test.ts  additions
ui/src/components/ComboRecorder.svelte  recorder + manual modifier checkboxes + main key selection + "Assign combo"
ui/src/components/Palette.svelte      wire up the combo / APP / macro categories; onEditApp / onEditMacro entries
ui/src/components/AppEditor.svelte    dialog: name, WM_CLASS, executable path, window list
ui/src/pages/MacroEditor.svelte       full page: step list (APP / wait / combo), move up and down, delete, recording mode
ui/src/pages/Keymap.svelte            pass onEditApp / onEditMacro through; mount AppEditor
ui/src/App.svelte                     routing gains "macro"
ui/src/lib/tauri.ts                   api.listWindows + mock
ui/src/lib/i18n.ts                    new strings
crates/wm/src/x11.rs                  pub fn list_windows() -> Vec<WindowInfo>
crates/wm/src/lib.rs                  pub struct WindowInfo; pub fn list_windows() cross-platform entry
apps/halokey/Cargo.toml / src/main.rs halokey-wm dependency; command list_windows
docs/03-config-format.md (+zh)        add a sentence on "the editors and the window list" to the actionLibrary section
```

---

### Task 1: `KeyboardEvent.code` → HID keycode table

**Files:**
- Create: `ui/src/model/hidcodes.ts`
- Test: `ui/src/model/__tests__/hidcodes.test.ts`

**Interfaces:**
- `usageFromCode(code: string): number | null` (`"KeyA"` → `0x04`, `"Digit1"` → `0x1E`, `"Enter"` → `0x28`, `"F13"` → `0x68`, `"Numpad1"` → `0x59`, `"ControlLeft"` → `0xE0`, unknown → `null`)
- `MODIFIER_USAGES: readonly number[]` = `[0xE0, 0xE1, 0xE2, 0xE3, 0xE4, 0xE5, 0xE6, 0xE7]`; `isModifier(usage: number): boolean`
- `comboEntries(modifiers: Iterable<number>, main: number | null): KeyEntry[]` (modifiers first, ascending and deduplicated, main key last; only modifiers when the main key is `null`)

- [ ] **Step 1: Write the failing tests**

```ts
import { describe, it, expect } from "vitest";
import { usageFromCode, isModifier, comboEntries, MODIFIER_USAGES } from "../hidcodes";
import { isAllowedKeyboardCode } from "../codes";

describe("hid codes", () => {
  it("maps browser codes to HID usages", () => {
    expect(usageFromCode("KeyA")).toBe(0x04);
    expect(usageFromCode("KeyZ")).toBe(0x1d);
    expect(usageFromCode("Digit1")).toBe(0x1e);
    expect(usageFromCode("Digit0")).toBe(0x27);
    expect(usageFromCode("Enter")).toBe(0x28);
    expect(usageFromCode("Escape")).toBe(0x29);
    expect(usageFromCode("Backspace")).toBe(0x2a);
    expect(usageFromCode("Tab")).toBe(0x2b);
    expect(usageFromCode("Space")).toBe(0x2c);
    expect(usageFromCode("Minus")).toBe(0x2d);
    expect(usageFromCode("BracketLeft")).toBe(0x2f);
    expect(usageFromCode("Backslash")).toBe(0x31);
    expect(usageFromCode("Semicolon")).toBe(0x33);
    expect(usageFromCode("Quote")).toBe(0x34);
    expect(usageFromCode("Backquote")).toBe(0x35);
    expect(usageFromCode("Comma")).toBe(0x36);
    expect(usageFromCode("Slash")).toBe(0x38);
    expect(usageFromCode("CapsLock")).toBe(0x39);
    expect(usageFromCode("F1")).toBe(0x3a);
    expect(usageFromCode("F12")).toBe(0x45);
    expect(usageFromCode("F13")).toBe(0x68);
    expect(usageFromCode("F24")).toBe(0x73);
    expect(usageFromCode("PrintScreen")).toBe(0x46);
    expect(usageFromCode("Insert")).toBe(0x49);
    expect(usageFromCode("ArrowRight")).toBe(0x4f);
    expect(usageFromCode("ArrowUp")).toBe(0x52);
    expect(usageFromCode("NumLock")).toBe(0x53);
    expect(usageFromCode("NumpadDivide")).toBe(0x54);
    expect(usageFromCode("NumpadEnter")).toBe(0x58);
    expect(usageFromCode("Numpad1")).toBe(0x59);
    expect(usageFromCode("Numpad0")).toBe(0x62);
    expect(usageFromCode("NumpadDecimal")).toBe(0x63);
    expect(usageFromCode("ContextMenu")).toBe(0x65);
    expect(usageFromCode("ControlLeft")).toBe(0xe0);
    expect(usageFromCode("MetaRight")).toBe(0xe7);
    expect(usageFromCode("Unidentified")).toBeNull();
    expect(usageFromCode("MediaPlayPause")).toBeNull();
    expect(usageFromCode("")).toBeNull();
  });
  it("only produces codes Rust accepts", () => {
    const codes = ["KeyA", "Digit5", "F13", "F24", "Numpad5", "ContextMenu", "MetaLeft", "Space", "ArrowDown"];
    for (const c of codes) expect(isAllowedKeyboardCode(usageFromCode(c)!), c).toBe(true);
  });
  it("builds combo entries with sorted modifiers first", () => {
    expect(MODIFIER_USAGES).toEqual([0xe0, 0xe1, 0xe2, 0xe3, 0xe4, 0xe5, 0xe6, 0xe7]);
    expect(isModifier(0xe3)).toBe(true);
    expect(isModifier(0x04)).toBe(false);
    expect(comboEntries([0xe3, 0xe0, 0xe3], 0x04)).toEqual([{ type: 2, code: 0xe0 }, { type: 2, code: 0xe3 }, { type: 2, code: 0x04 }]);
    expect(comboEntries([], 0x28)).toEqual([{ type: 2, code: 0x28 }]);
    expect(comboEntries([0xe1], null)).toEqual([{ type: 2, code: 0xe1 }]);
  });
});
```

- [ ] **Step 2: Run and confirm they fail** — `cd ui && npx vitest run src/model/__tests__/hidcodes.test.ts` → module not found.

- [ ] **Step 3: Implement**

```ts
import type { KeyEntry } from "./keymap";

// Browser KeyboardEvent.code → USB HID keyboard page usage. Lists only the keys accepted by Rust `is_allowed_keyboard_code`.
const FIXED: Record<string, number> = {
  Enter: 0x28, Escape: 0x29, Backspace: 0x2a, Tab: 0x2b, Space: 0x2c, Minus: 0x2d, Equal: 0x2e, BracketLeft: 0x2f, BracketRight: 0x30,
  Backslash: 0x31, IntlHash: 0x32, Semicolon: 0x33, Quote: 0x34, Backquote: 0x35, Comma: 0x36, Period: 0x37, Slash: 0x38, CapsLock: 0x39,
  PrintScreen: 0x46, ScrollLock: 0x47, Pause: 0x48, Insert: 0x49, Home: 0x4a, PageUp: 0x4b, Delete: 0x4c, End: 0x4d, PageDown: 0x4e,
  ArrowRight: 0x4f, ArrowLeft: 0x50, ArrowDown: 0x51, ArrowUp: 0x52, NumLock: 0x53, NumpadDivide: 0x54, NumpadMultiply: 0x55,
  NumpadSubtract: 0x56, NumpadAdd: 0x57, NumpadEnter: 0x58, Numpad0: 0x62, NumpadDecimal: 0x63, ContextMenu: 0x65,
  ControlLeft: 0xe0, ShiftLeft: 0xe1, AltLeft: 0xe2, MetaLeft: 0xe3, ControlRight: 0xe4, ShiftRight: 0xe5, AltRight: 0xe6, MetaRight: 0xe7,
};

export function usageFromCode(code: string): number | null {
  if (!code) return null;
  if (code in FIXED) return FIXED[code]!;
  let m = /^Key([A-Z])$/.exec(code);
  if (m) return 0x04 + (m[1]!.charCodeAt(0) - 65);
  m = /^Digit([0-9])$/.exec(code);
  if (m) return m[1] === "0" ? 0x27 : 0x1e + (Number(m[1]) - 1);
  m = /^F([0-9]{1,2})$/.exec(code);
  if (m) { const n = Number(m[1]); if (n >= 1 && n <= 12) return 0x3a + n - 1; if (n >= 13 && n <= 24) return 0x68 + n - 13; return null; }
  m = /^Numpad([1-9])$/.exec(code);
  if (m) return 0x59 + Number(m[1]) - 1;
  return null;
}

export const MODIFIER_USAGES: readonly number[] = [0xe0, 0xe1, 0xe2, 0xe3, 0xe4, 0xe5, 0xe6, 0xe7];
export const isModifier = (usage: number) => usage >= 0xe0 && usage <= 0xe7;

/** Modifiers first, ascending and deduplicated, main key last, consistent with Rust's press_order. */
export function comboEntries(modifiers: Iterable<number>, main: number | null): KeyEntry[] {
  const mods = [...new Set(modifiers)].filter(isModifier).sort((a, b) => a - b);
  const entries: KeyEntry[] = mods.map((code) => ({ type: 2, code }));
  if (main !== null) entries.push({ type: 2, code: main });
  return entries;
}
```

- [ ] **Step 4: Run the tests** → all green; `npm run check` 0 errors.
- [ ] **Step 5: Commit** `git add ui && git commit -m "feat(ui): browser key codes to HID usages and combo entry builder"` (with Co-Authored-By).

---

### Task 2: Draft reducer — adding, deleting and changing action library items, and the reference check

**Files:**
- Modify: `ui/src/model/draft.ts`
- Test: `ui/src/model/__tests__/draft.test.ts`

**Interfaces:**
- `newUuid(): string` (`crypto.randomUUID()`)
- `nextSlot(map: HostKeymap, kind: "application" | "macro"): number | null` (the lowest unused 0–15 within the same kind; `null` when full)
- `upsertLibraryItem(d: Draft, item: NamedHostAction): Draft` (replace or append by `id`; dirty)
- `libraryReferences(map: HostKeymap, id: string): string[]` (same format as `haloReferences`: `"顶部按键 › 单击"`, `"Layer 2 · 中间按键 › 长按"`; halo options never reference the action library, so they are not scanned)
- `deleteLibraryItem(d: Draft, id: string): { draft: Draft; blockedBy: string[] }`
- `libraryItems(map: HostKeymap, kind: "application" | "macro"): NamedHostAction[]` (sorted by slot)

- [ ] **Step 1: Write the failing tests (append to `draft.test.ts`)**

```ts
import { newUuid, nextSlot, upsertLibraryItem, deleteLibraryItem, libraryReferences, libraryItems } from "../draft";
import type { NamedHostAction } from "../keymap";
// … import list

describe("draft action library", () => {
  const loadApps = (): HostKeymap => JSON.parse(readFileSync(resolve(__dirname, "../../../../docs/examples/switch-apps-and-macro.json"), "utf8"));
  const app = (id: string, slot: number, name = "X"): NamedHostAction => ({ id, name, slot, action: { application: { _0: { bundleIdentifier: "x", path: "", name } } } });
  it("generates uuids and allocates slots per kind", () => {
    expect(newUuid()).toMatch(/^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/);
    let d = loadSaved(initialDraft(), load());
    expect(nextSlot(d.map!, "application")).toBe(0);
    d = upsertLibraryItem(d, app("11111111-1111-4111-8111-111111111111", 0, "A"));
    d = upsertLibraryItem(d, app("22222222-2222-4222-8222-222222222222", 2, "C"));
    expect(nextSlot(d.map!, "application")).toBe(1);
    expect(nextSlot(d.map!, "macro")).toBe(0);
    expect(libraryItems(d.map!, "application").map((i) => i.name)).toEqual(["A", "C"]);
    expect(d.dirty).toBe(true);
    for (let s = 0; s < 16; s++) d = upsertLibraryItem(d, app(`33333333-3333-4333-8333-${String(s).padStart(12, "0")}`, s));
    expect(nextSlot(d.map!, "application")).toBeNull();
  });
  it("lists references and blocks deleting a referenced item", () => {
    let d = loadSaved(initialDraft(), load());
    const id = "44444444-4444-4444-8444-444444444444";
    d = upsertLibraryItem(d, app(id, 0, "Chrome"));
    d = assignAction(select(d, { layer: 0, index: 0, gesture: "long" }), { library: { _0: id } });
    d = assignAction(select(d, { layer: 1, index: 2, gesture: "press" }), { library: { _0: id } });
    expect(libraryReferences(d.map!, id)).toEqual(["顶部按键 › 长按", "Layer 1 · 底部按键 › 单击"]);
    const r = deleteLibraryItem(d, id);
    expect(r.blockedBy).toHaveLength(2);
    expect(r.draft.map!.actionLibrary).toHaveLength(1);
    d = clearGesture(select(d, { layer: 0, index: 0, gesture: "long" }));
    d = clearGesture(select(d, { layer: 1, index: 2, gesture: "press" }));
    const r2 = deleteLibraryItem(d, id);
    expect(r2.blockedBy).toEqual([]);
    expect(r2.draft.map!.actionLibrary).toBeUndefined();
  });
  it("keeps the example's inline actions untouched", () => {
    const m = loadApps();
    expect(libraryItems(m, "application")).toEqual([]);
    expect(nextSlot(m, "macro")).toBe(0);
  });
});
```

- [ ] **Step 2: Run and confirm they fail** → the functions do not exist.

- [ ] **Step 3: Implement (append to `draft.ts`)**

```ts
import type { NamedHostAction } from "./keymap";

// ---- Action library (apps / macros) ----

export const newUuid = (): string => crypto.randomUUID();

const kindOf = (item: NamedHostAction): "application" | "macro" | null => "application" in item.action ? "application" : "macro" in item.action ? "macro" : null;

export function libraryItems(map: HostKeymap, kind: "application" | "macro"): NamedHostAction[] {
  return (map.actionLibrary ?? []).filter((i) => kindOf(i) === kind).sort((a, b) => a.slot - b.slot);
}

/** The lowest free number 0–15 among actions of the same kind; returns null when full. */
export function nextSlot(map: HostKeymap, kind: "application" | "macro"): number | null {
  const used = new Set(libraryItems(map, kind).map((i) => i.slot));
  for (let s = 0; s < 16; s++) if (!used.has(s)) return s;
  return null;
}

export function upsertLibraryItem(d: Draft, item: NamedHostAction): Draft {
  if (!d.map) return d;
  const map = clone(d.map);
  map.actionLibrary ??= [];
  const i = map.actionLibrary.findIndex((x) => x.id === item.id);
  if (i >= 0) map.actionLibrary[i] = clone(item); else map.actionLibrary.push(clone(item));
  return { ...d, map, dirty: true };
}

/** Who uses this library item: gesture actions of the base layer and each layer (halo options cannot reference the library). */
export function libraryReferences(map: HostKeymap, id: string): string[] {
  const refs: string[] = [];
  const isRef = (a: HostAction | null | undefined) => !!a && "library" in a && (a as { library: { _0: string } }).library._0 === id;
  const scan = (controls: ControlActionMap[], prefix: string) => {
    for (const c of controls) {
      const name = CONTROL_NAMES[c.index] ?? `Control ${c.index}`;
      if (isRef(c.pressAction)) refs.push(`${prefix}${name} › ${GESTURE_NAME.press}`);
      if (isRef(c.doublePressAction)) refs.push(`${prefix}${name} › ${GESTURE_NAME.double}`);
      if (isRef(c.longPressAction)) refs.push(`${prefix}${name} › ${GESTURE_NAME.long}`);
    }
  };
  scan(map.controls, "");
  for (const l of map.layers ?? []) scan(l.controls, `Layer ${l.id} · `);
  return refs;
}

export function deleteLibraryItem(d: Draft, id: string): { draft: Draft; blockedBy: string[] } {
  if (!d.map) return { draft: d, blockedBy: [] };
  const blockedBy = libraryReferences(d.map, id);
  if (blockedBy.length) return { draft: d, blockedBy };
  const map = clone(d.map);
  map.actionLibrary = (map.actionLibrary ?? []).filter((i) => i.id !== id);
  if (!map.actionLibrary.length) delete map.actionLibrary;
  return { draft: { ...d, map, dirty: true }, blockedBy: [] };
}
```

`GESTURE_NAME` and `clone` are already in the file (phase 3). `crypto.randomUUID` is available in jsdom (Node 22); if `npm run check` complains about types, add `"DOM"` to `lib` (`@tsconfig/svelte` already includes it).

- [ ] **Step 4: Run the tests** → all green.
- [ ] **Step 5: Commit** `git add ui && git commit -m "feat(ui): action-library upsert, slots, references and delete in the draft reducer"`.

---

### Task 3: Combo recorder + the palette's "Combo" category

**Files:**
- Create: `ui/src/components/ComboRecorder.svelte`
- Modify: `ui/src/components/Palette.svelte`, `ui/src/lib/i18n.ts`
- Test: `ui/src/components/__tests__/combo.test.svelte.ts`

**Interfaces:**
- `ComboRecorder` props: `{ onAssign: (entries: KeyEntry[]) => void; assignLabel?: string }`.
  - Recorder `button.rec` (focusable, `data-role="combo-rec"`): once focused, every `keydown` is `preventDefault`ed; modifiers are added to the set, and a non-modifier becomes the main key (replacing the old one); when `usageFromCode` returns `null`, the state does not change and `t("不支持这个键")` is shown; `Escape` (in the recorder) clears.
  - Manual area: 8 modifier checkboxes (`data-mod={usage}`) + main key `<select data-role="combo-main">` (options come from the keycaps of common / letters / fkeys / keypad in `CATEGORIES`, using `keyName`).
  - Preview: `entriesLabel(comboEntries(mods, main))`; the "Assign combo" button (`data-role="combo-assign"`) is disabled when there are no keys; clicking it calls `onAssign(comboEntries(...))` and clears.
- Palette: `category === "combo"` renders `<ComboRecorder onAssign={emitEntries} />` (gesture mode writes the draft, action mode calls back).

- [ ] **Step 1: Write the failing tests**

```ts
import { describe, it, expect, afterEach } from "vitest";
import { mount, unmount, flushSync } from "svelte";
import ComboRecorder from "../ComboRecorder.svelte";
import { setLang } from "../../lib/i18n";
import type { KeyEntry } from "../../model/keymap";

let app: ReturnType<typeof mount> | undefined;
afterEach(() => { if (app) unmount(app); app = undefined; document.body.innerHTML = ""; });
const key = (el: Element, code: string, extra: KeyboardEventInit = {}) => { const ev = new KeyboardEvent("keydown", { code, bubbles: true, cancelable: true, ...extra }); el.dispatchEvent(ev); return ev; };

describe("combo recorder", () => {
  it("records modifiers + one main key, ignores unknown keys, assigns sorted entries", () => {
    setLang("zh");
    const got: KeyEntry[][] = [];
    app = mount(ComboRecorder, { target: document.body, props: { onAssign: (e: KeyEntry[]) => got.push(e) } });
    flushSync();
    const rec = document.querySelector("[data-role=combo-rec]")!;
    const assign = document.querySelector("[data-role=combo-assign]") as HTMLButtonElement;
    expect(assign.disabled).toBe(true);
    expect(key(rec, "MetaLeft").defaultPrevented).toBe(true);
    key(rec, "ShiftLeft");
    key(rec, "KeyA");
    flushSync();
    expect(document.body.textContent).toContain("⇧⌘A");
    key(rec, "MediaPlayPause");
    flushSync();
    expect(document.body.textContent).toContain("不支持这个键");
    key(rec, "KeyB");
    flushSync();
    expect(document.body.textContent).toContain("⇧⌘B");
    assign.click();
    flushSync();
    expect(got).toEqual([[{ type: 2, code: 0xe1 }, { type: 2, code: 0xe3 }, { type: 2, code: 0x05 }]]);
    expect(assign.disabled).toBe(true);
  });
  it("supports manual modifiers and main key, and Escape clears", () => {
    setLang("zh");
    const got: KeyEntry[][] = [];
    app = mount(ComboRecorder, { target: document.body, props: { onAssign: (e: KeyEntry[]) => got.push(e) } });
    flushSync();
    (document.querySelector("input[data-mod='224']") as HTMLInputElement).click();
    const main = document.querySelector("select[data-role=combo-main]") as HTMLSelectElement;
    main.value = "40"; main.dispatchEvent(new Event("change", { bubbles: true }));
    flushSync();
    expect(document.body.textContent).toContain("⌃Enter");
    (document.querySelector("[data-role=combo-assign]") as HTMLButtonElement).click();
    flushSync();
    expect(got[0]).toEqual([{ type: 2, code: 0xe0 }, { type: 2, code: 0x28 }]);
    const rec = document.querySelector("[data-role=combo-rec]")!;
    key(rec, "KeyC"); flushSync();
    key(rec, "Escape"); flushSync();
    expect((document.querySelector("[data-role=combo-assign]") as HTMLButtonElement).disabled).toBe(true);
  });
});
```

- [ ] **Step 2: Run and confirm they fail** → module not found.

- [ ] **Step 3: `ComboRecorder.svelte`**

```svelte
<script lang="ts">
  import { t } from "../lib/i18n";
  import { usageFromCode, isModifier, comboEntries, MODIFIER_USAGES } from "../model/hidcodes";
  import { CATEGORIES } from "../model/codes";
  import { keyName, entriesLabel } from "../model/labels";
  import type { KeyEntry } from "../model/keymap";
  let { onAssign, assignLabel }: { onAssign: (entries: KeyEntry[]) => void; assignLabel?: string } = $props();
  let mods = $state<Set<number>>(new Set());
  let main = $state<number | null>(null);
  let hint = $state("");
  const entries = $derived(comboEntries(mods, main));
  const MAIN_KEYS = CATEGORIES.filter((c) => ["common", "letters", "fkeys", "keypad"].includes(c.id)).flatMap((c) => c.keycaps ?? []).filter((k) => !isModifier(k.entry.code) && k.entry.code !== 0);
  function onKey(e: KeyboardEvent) {
    e.preventDefault();
    if (e.code === "Escape") { mods = new Set(); main = null; hint = ""; return; }
    const usage = usageFromCode(e.code);
    if (usage === null) { hint = t("不支持这个键"); return; }
    hint = "";
    if (isModifier(usage)) { const s = new Set(mods); s.add(usage); mods = s; } else main = usage;
  }
  function toggleMod(u: number) { const s = new Set(mods); if (s.has(u)) s.delete(u); else s.add(u); mods = s; }
  function assign() { if (!entries.length) return; onAssign(entries); mods = new Set(); main = null; hint = ""; }
</script>

<div class="combo">
  <button class="rec" data-role="combo-rec" onkeydown={onKey}>
    <span class="preview">{entries.length ? entriesLabel(entries) : t("点这里，然后按下组合键")}</span>
    <small>{hint || t("录制：先按修饰键再按主键；Esc 清空")}</small>
  </button>
  <div class="manual">
    {#each MODIFIER_USAGES as u}
      <label><input type="checkbox" data-mod={u} checked={mods.has(u)} onchange={() => toggleMod(u)} /> {keyName({ type: 2, code: u })}</label>
    {/each}
    <select data-role="combo-main" value={main === null ? "" : String(main)} onchange={(e) => { const v = (e.target as HTMLSelectElement).value; main = v === "" ? null : Number(v); }}>
      <option value="">{t("主键…")}</option>
      {#each MAIN_KEYS as k}<option value={String(k.entry.code)}>{k.label}</option>{/each}
    </select>
    <button class="primary" data-role="combo-assign" disabled={!entries.length} onclick={assign}>{assignLabel ?? t("分配组合键")}</button>
  </div>
</div>

<style>
  .combo { display: flex; flex-direction: column; gap: 12px; }
  .rec { display: flex; flex-direction: column; align-items: center; gap: 4px; padding: 18px; border: 1px dashed var(--muted); border-radius: 10px; background: var(--card); min-height: 80px; }
  .rec:focus { outline: 2px solid var(--accent); border-color: transparent; }
  .preview { font-size: 18px; font-weight: 600; }
  .rec small { color: var(--muted); font-size: 12px; }
  .manual { display: flex; flex-wrap: wrap; gap: 10px 14px; align-items: center; font-size: 13px; }
  .manual label { display: inline-flex; align-items: center; gap: 4px; }
</style>
```

`entriesLabel` must be exported from `labels.ts` (`export`ed since phase 2). Add to the English table: `"点这里，然后按下组合键": "Click here, then press the combo"`, `"录制：先按修饰键再按主键；Esc 清空": "Recording: modifiers first, then the main key; Esc clears"`, `"不支持这个键": "That key is not supported"`, `"主键…": "Main key…"`, `"分配组合键": "Assign combo"`.

- [ ] **Step 4: Wire into Palette**

Before the `{:else}` branch add:

```svelte
    {:else if category === "combo"}
      <ComboRecorder onAssign={emitEntries} />
```

and `import ComboRecorder from "./ComboRecorder.svelte";`.

- [ ] **Step 5: Run** `npm test && npm run check && npm run build`; in the browser: keymap page → Combo → click the recorder and press Ctrl+Shift+T → "Assign combo" → the card shows `⌃⇧T`.
- [ ] **Step 6: Commit** `git add ui && git commit -m "feat(ui): combo recorder with manual fallback in the palette"`.

---

### Task 4: Rust `list_windows`

**Files:**
- Modify: `crates/wm/src/lib.rs`, `crates/wm/src/x11.rs`, `apps/halokey/Cargo.toml`, `apps/halokey/src/main.rs`, `ui/src/lib/tauri.ts`
- Test: `#[cfg(test)]` in `crates/wm/src/lib.rs` (the pure function `WindowInfo::dedup_sorted`), `ui/src/lib/__tests__/tauri.test.ts`

**Interfaces:**
- `halokey_wm::WindowInfo { pub class: String, pub instance: String, pub title: String, pub exe: String }` (serde `camelCase`)
- `halokey_wm::list_windows() -> Result<Vec<WindowInfo>, String>`: Linux uses X11 (for each window in `_NET_CLIENT_LIST`, read `WM_CLASS`, `_NET_WM_NAME` (UTF8_STRING, falling back to `WM_NAME`), `_NET_WM_PID` → `/proc/<pid>/exe`), dropping entries with an empty class, deduplicating by class (keeping the first title) and sorting by class; off Linux `Err("No window list on this platform yet")`.
- `WindowInfo::dedup_sorted(items: Vec<WindowInfo>) -> Vec<WindowInfo>` (pure function, testable).
- Tauri command `list_windows() -> ListWindows { windows: Vec<WindowInfo>, error: Option<String> }` (`async`, does not touch the device thread).
- Frontend `api.listWindows(): Promise<{ windows: WindowInfo[]; error: string | null }>`; the mock returns two fake windows `[{ class: "google-chrome", instance: "google-chrome", title: "Chrome", exe: "/usr/bin/google-chrome" }, { class: "org.gnome.TextEditor", instance: "gnome-text-editor", title: "Text Editor", exe: "/usr/bin/gnome-text-editor" }]`.

- [ ] **Step 1: Write the failing tests**

End of `crates/wm/src/lib.rs`:

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dedup_sorted_keeps_first_title_per_class_and_sorts() {
        let w = |class: &str, title: &str| WindowInfo {
            class: class.into(),
            instance: class.to_ascii_lowercase(),
            title: title.into(),
            exe: String::new(),
        };
        let out = WindowInfo::dedup_sorted(vec![w("Zed", "z1"), w("chrome", "c1"), w("Zed", "z2"), w("", "no class")]);
        assert_eq!(out.len(), 2);
        assert_eq!((out[0].class.as_str(), out[0].title.as_str()), ("chrome", "c1"));
        assert_eq!((out[1].class.as_str(), out[1].title.as_str()), ("Zed", "z1"));
    }
}
```

Append to `ui/src/lib/__tests__/tauri.test.ts`:

```ts
  it("mock window list has classes", async () => {
    const r = await api.listWindows();
    expect(r.error).toBeNull();
    expect(r.windows.map((w) => w.class)).toContain("google-chrome");
  });
```

Run: `cargo test -p halokey-wm 2>&1 | grep -E "^error|cannot find"`; `npx vitest run src/lib/__tests__/tauri.test.ts` → both fail.

- [ ] **Step 2: Implement wm**

Add `serde = { version = "1", features = ["derive"] }` to `crates/wm/Cargo.toml` (serde is already in the workspace, same version as the other crates). `lib.rs`:

```rust
use serde::{Deserialize, Serialize};

/// A top-level window that is currently open, for the APP editor to pick from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WindowInfo {
    /// The class of WM_CLASS (written to `bundleIdentifier` on Linux).
    pub class: String,
    pub instance: String,
    pub title: String,
    /// `/proc/<pid>/exe`, empty if unavailable.
    pub exe: String,
}

impl WindowInfo {
    /// Drop entries without a class, deduplicate by class (keeping the title that appears first), and sort by class case-insensitively.
    pub fn dedup_sorted(items: Vec<WindowInfo>) -> Vec<WindowInfo> {
        let mut seen = std::collections::HashSet::new();
        let mut out: Vec<WindowInfo> = items
            .into_iter()
            .filter(|w| !w.class.is_empty())
            .filter(|w| seen.insert(w.class.to_ascii_lowercase()))
            .collect();
        out.sort_by_key(|w| w.class.to_ascii_lowercase());
        out
    }
}

/// List the current top-level windows; returns the reason when there is no backend.
pub fn list_windows() -> Result<Vec<WindowInfo>, String> {
    #[cfg(target_os = "linux")]
    {
        x11::list_windows().map_err(|e| e.to_string())
    }
    #[cfg(not(target_os = "linux"))]
    {
        Err("No window list on this platform yet".to_string())
    }
}
```

Add to `x11.rs` (a separate short-lived connection, not reusing `X11Launcher`, because the launcher instance lives in the device thread):

```rust
/// Enumerate the windows in `_NET_CLIENT_LIST`: WM_CLASS, title, executable.
pub fn list_windows() -> Result<Vec<crate::WindowInfo>, Box<dyn std::error::Error>> {
    let (conn, screen) = x11rb::connect(None)?;
    let root = conn.setup().roots[screen].root;
    let atom = |name: &[u8]| -> Result<u32, Box<dyn std::error::Error>> { Ok(conn.intern_atom(false, name)?.reply()?.atom) };
    let net_client_list = atom(b"_NET_CLIENT_LIST")?;
    let net_wm_name = atom(b"_NET_WM_NAME")?;
    let utf8_string = atom(b"UTF8_STRING")?;
    let net_wm_pid = atom(b"_NET_WM_PID")?;
    let windows: Vec<Window> = conn
        .get_property(false, root, net_client_list, AtomEnum::WINDOW, 0, 4096)?
        .reply()?
        .value32()
        .map(|v| v.collect())
        .unwrap_or_default();
    let mut out = Vec::new();
    for w in windows {
        let (class, instance) = match WmClass::get(&conn, w).ok().and_then(|c| c.reply().ok()).flatten() {
            Some(c) => (String::from_utf8_lossy(c.class()).into_owned(), String::from_utf8_lossy(c.instance()).into_owned()),
            None => continue,
        };
        let title = conn
            .get_property(false, w, net_wm_name, utf8_string, 0, 1024)
            .ok()
            .and_then(|c| c.reply().ok())
            .map(|r| String::from_utf8_lossy(&r.value).into_owned())
            .filter(|s| !s.is_empty())
            .or_else(|| {
                conn.get_property(false, w, AtomEnum::WM_NAME, AtomEnum::STRING, 0, 1024)
                    .ok()
                    .and_then(|c| c.reply().ok())
                    .map(|r| String::from_utf8_lossy(&r.value).into_owned())
            })
            .unwrap_or_default();
        let exe = conn
            .get_property(false, w, net_wm_pid, AtomEnum::CARDINAL, 0, 1)
            .ok()
            .and_then(|c| c.reply().ok())
            .and_then(|r| r.value32().and_then(|mut v| v.next()))
            .and_then(|pid| std::fs::read_link(format!("/proc/{pid}/exe")).ok())
            .map(|p| p.display().to_string())
            .unwrap_or_default();
        out.push(crate::WindowInfo { class, instance, title, exe });
    }
    Ok(crate::WindowInfo::dedup_sorted(out))
}
```

(`WmClass::get(...).reply()` returns `Result<Option<WmClass>>`, so the `.ok().flatten()` form must be adjusted to the actual types; in x11rb 0.14 `WmClass::get` returns `Result<WmClassCookie>`, and `reply()` returns `Result<Option<WmClass>>`.)

- [ ] **Step 3: App command and frontend bridge**

Add `halokey-wm = { path = "../../crates/wm" }` to `apps/halokey/Cargo.toml`. `main.rs`:

```rust
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ListWindows {
    windows: Vec<halokey_wm::WindowInfo>,
    error: Option<String>,
}

/// List of current top-level windows, for the APP editor to pick from; when unavailable, gives the reason instead of failing.
#[tauri::command]
async fn list_windows() -> ListWindows {
    match halokey_wm::list_windows() {
        Ok(windows) => ListWindows { windows, error: None },
        Err(e) => ListWindows { windows: Vec::new(), error: Some(e) },
    }
}
```

Register it in `generate_handler!`. `tauri.ts`:

```ts
export type WindowInfo = { class: string; instance: string; title: string; exe: string };
// in api:
  listWindows: (): Promise<{ windows: WindowInfo[]; error: string | null }> => isTauri() ? invoke("list_windows") : Promise.resolve({ windows: [{ class: "google-chrome", instance: "google-chrome", title: "Chrome", exe: "/usr/bin/google-chrome" }, { class: "org.gnome.TextEditor", instance: "gnome-text-editor", title: "Text Editor", exe: "/usr/bin/gnome-text-editor" }], error: null }),
```

- [ ] **Step 4: Verify** `cargo test -p halokey-wm`, `cargo clippy --workspace --all-targets -- -D warnings`, `npm test`; on this machine: `cargo run -p halokey-cli -- --help` needs no change. Hardware: in the APP editor of the next task, "Pick from open windows" shows the currently open windows (GNOME/X11).
- [ ] **Step 5: Commit** `git add -A && git commit -m "feat(wm,app): list top-level X11 windows for the APP editor"`.

---

### Task 5: APP editor dialog + the palette's "APP" category

**Files:**
- Create: `ui/src/components/AppEditor.svelte`
- Modify: `ui/src/components/Palette.svelte`, `ui/src/pages/Keymap.svelte`, `ui/src/lib/i18n.ts`
- Test: `ui/src/pages/__tests__/app-editor.test.svelte.ts`

**Interfaces:**
- `AppEditor` props: `{ draft: Draft (bindable); itemId: string | null; onClose: (savedId: string | null) => void }`; a modal dialog (`role="dialog"`, clicking the backdrop outside = cancel). Fields: name (`data-role="app-name"`), WM_CLASS (`data-role="app-class"`, written to `bundleIdentifier`), executable path (`data-role="app-path"`); "Pick from open windows" area: `api.listWindows()` on mount, a list of `button[data-window=<class>]`, where one click fills in class / title (if the name is empty) / exe; when unavailable, show the `error` text and everything else works as usual. Save: the name must be non-empty and ≤ 200 characters and at least one of class and path non-empty, otherwise show a readable message; for a new item `slot = nextSlot(map, "application")`, with the message "At most 16 apps" when full; `upsertLibraryItem` → `onClose(id)`. Delete (editing an existing one) → `deleteLibraryItem`, showing the reference list if it is referenced.
- New Palette props: `onEditApp?: (id: string | null) => void`, `onEditMacro?: (id: string | null) => void`; APP category cards are `A{slot}` + name + class in small text, with ✎ on the right (`data-edit-app={id}`) and "＋ Add app" at the end (`data-role="new-app"`); clicking a card in gesture mode = `assignAction({ library: { _0: id } })`, in action mode = inline `item.action` (done in phase 3).
- `Keymap.svelte`: holds `appEditing: { id: string | null } | null` and renders `<AppEditor>`; on `onClose(savedId)`, if it was new and `savedId` is non-empty → `assignAction(draft, { library: { _0: savedId } })` to the currently selected gesture.

- [ ] **Step 1: Write the failing tests**

```ts
import { describe, it, expect, afterEach } from "vitest";
import { mount, unmount, flushSync } from "svelte";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import Keymap from "../Keymap.svelte";
import { initialDraft, loadSaved, type Draft } from "../../model/draft";
import type { HostKeymap } from "../../model/keymap";
import { setLang } from "../../lib/i18n";

const load = (): HostKeymap => JSON.parse(readFileSync(resolve(__dirname, "../../../../docs/examples/halo-menu.json"), "utf8"));
let app: ReturnType<typeof mount> | undefined;
afterEach(() => { if (app) unmount(app); app = undefined; document.body.innerHTML = ""; });
const buttons = () => [...document.querySelectorAll("button")] as HTMLButtonElement[];
const byText = (t: string) => buttons().find((b) => b.textContent?.trim() === t);
const tick = () => new Promise((r) => setTimeout(r, 0));
const setInput = (el: HTMLInputElement, v: string) => { el.value = v; el.dispatchEvent(new Event("input", { bubbles: true })); };

describe("APP editor", () => {
  it("adds an app from the window list and assigns it to the selected gesture", async () => {
    setLang("zh");
    const draft = $state<{ v: Draft }>({ v: loadSaved(initialDraft(), load()) });
    app = mount(Keymap, { target: document.body, props: { get draft() { return draft.v; }, set draft(d: Draft) { draft.v = d; }, snapshot: null } });
    flushSync();
    byText("APP")!.click();
    flushSync();
    (document.querySelector("[data-role=new-app]") as HTMLButtonElement).click();
    await tick(); await tick();
    flushSync();
    expect(document.querySelector("[role=dialog]")).toBeTruthy();
    (document.querySelector("button[data-window='google-chrome']") as HTMLButtonElement).click();
    flushSync();
    expect((document.querySelector("input[data-role=app-class]") as HTMLInputElement).value).toBe("google-chrome");
    expect((document.querySelector("input[data-role=app-name]") as HTMLInputElement).value).toBe("Chrome");
    byText("保存")!.click();
    flushSync();
    const lib = draft.v.map!.actionLibrary!;
    expect(lib).toHaveLength(1);
    expect(lib[0]!.slot).toBe(0);
    expect(lib[0]!.action).toEqual({ application: { _0: { bundleIdentifier: "google-chrome", path: "/usr/bin/google-chrome", name: "Chrome" } } });
    expect(draft.v.map!.controls[0]!.pressAction).toEqual({ library: { _0: lib[0]!.id } });
    expect(document.querySelector("[role=dialog]")).toBeNull();
    expect(document.body.textContent).toContain("A0");
  });
  it("validates and blocks deleting a referenced app", async () => {
    setLang("zh");
    const draft = $state<{ v: Draft }>({ v: loadSaved(initialDraft(), load()) });
    app = mount(Keymap, { target: document.body, props: { get draft() { return draft.v; }, set draft(d: Draft) { draft.v = d; }, snapshot: null } });
    flushSync();
    byText("APP")!.click(); flushSync();
    (document.querySelector("[data-role=new-app]") as HTMLButtonElement).click();
    await tick(); flushSync();
    byText("保存")!.click(); flushSync();
    expect(document.body.textContent).toContain("名称不能为空");
    setInput(document.querySelector("input[data-role=app-name]") as HTMLInputElement, "Editor");
    byText("保存")!.click(); flushSync();
    expect(document.body.textContent).toContain("WM_CLASS 和路径至少填一个");
    setInput(document.querySelector("input[data-role=app-class]") as HTMLInputElement, "gnome-text-editor");
    byText("保存")!.click(); flushSync();
    const id = draft.v.map!.actionLibrary![0]!.id;
    (document.querySelector(`button[data-edit-app='${id}']`) as HTMLButtonElement).click();
    await tick(); flushSync();
    byText("删除")!.click(); flushSync();
    expect(document.body.textContent).toContain("顶部按键 › 单击");
    expect(draft.v.map!.actionLibrary).toHaveLength(1);
  });
});
```

- [ ] **Step 2: Run and confirm they fail**.

- [ ] **Step 3: `AppEditor.svelte`**

```svelte
<script lang="ts">
  import { onMount } from "svelte";
  import { t } from "../lib/i18n";
  import { api, type WindowInfo } from "../lib/tauri";
  import { newUuid, nextSlot, upsertLibraryItem, deleteLibraryItem, type Draft } from "../model/draft";
  import type { ApplicationTarget } from "../model/keymap";

  let { draft = $bindable(), itemId, onClose }: { draft: Draft; itemId: string | null; onClose: (savedId: string | null) => void } = $props();
  // svelte-ignore state_referenced_locally
  const existing = itemId ? (draft.map?.actionLibrary ?? []).find((i) => i.id === itemId) ?? null : null;
  const target: ApplicationTarget | null = existing && "application" in existing.action ? (existing.action as { application: { _0: ApplicationTarget } }).application._0 : null;
  let name = $state(existing?.name ?? "");
  let cls = $state(target?.bundleIdentifier ?? "");
  let path = $state(target?.path ?? "");
  let windows = $state<WindowInfo[]>([]);
  let listError = $state("");
  let problems = $state<string[]>([]);
  let blocked = $state<string[]>([]);
  onMount(async () => { try { const r = await api.listWindows(); windows = r.windows; listError = r.error ?? ""; } catch (e) { listError = String(e); } });

  function pick(w: WindowInfo) { cls = w.class; if (!path) path = w.exe; if (!name.trim()) name = w.title || w.class; }
  function save() {
    const p: string[] = [];
    if (!name.trim()) p.push(t("名称不能为空")); else if ([...name.trim()].length > 200) p.push(t("名称不能超过 200 字"));
    if (!cls.trim() && !path.trim()) p.push(t("WM_CLASS 和路径至少填一个"));
    problems = p;
    if (p.length) return;
    const id = existing?.id ?? newUuid();
    const slot = existing?.slot ?? nextSlot(draft.map!, "application");
    if (slot === null) { problems = [t("应用最多 16 个")]; return; }
    draft = upsertLibraryItem(draft, { id, name: name.trim(), slot, action: { application: { _0: { bundleIdentifier: cls.trim(), path: path.trim(), name: name.trim() } } } });
    onClose(id);
  }
  function remove() {
    if (!existing) return;
    const r = deleteLibraryItem(draft, existing.id);
    if (r.blockedBy.length) { blocked = r.blockedBy; return; }
    draft = r.draft; onClose(null);
  }
</script>

<div class="backdrop" role="presentation" onmousedown={(e) => { if (e.target === e.currentTarget) onClose(null); }}>
  <div class="dialog" role="dialog" aria-modal="true">
    <h3>{existing ? t("编辑 APP") : t("添加 APP")}</h3>
    <label>{t("名称")}<input data-role="app-name" bind:value={name} placeholder={t("显示名称")} /></label>
    <label>WM_CLASS<input data-role="app-class" bind:value={cls} placeholder="google-chrome" /></label>
    <label>{t("可执行文件路径")}<input data-role="app-path" bind:value={path} placeholder="/usr/bin/google-chrome" /></label>
    <div class="windows">
      <div class="muted">{t("从当前打开的窗口选")}{#if listError}: {listError}{/if}</div>
      <div class="list">
        {#each windows as w}<button data-window={w.class} onclick={() => pick(w)}><b>{w.class}</b><small>{w.title}</small></button>{/each}
        {#if !windows.length && !listError}<span class="muted">{t("没有找到窗口")}</span>{/if}
      </div>
    </div>
    {#if problems.length}<p class="bad">{problems.join("; ")}</p>{/if}
    {#if blocked.length}<p class="bad">{t("被以下位置引用，无法删除")}: {blocked.join(", ")}</p>{/if}
    <footer>
      {#if existing}<button onclick={remove}>{t("删除")}</button>{/if}
      <button onclick={() => onClose(null)}>{t("取消")}</button>
      <button class="primary" onclick={save}>{t("保存")}</button>
    </footer>
  </div>
</div>

<style>
  .backdrop { position: fixed; inset: 0; background: rgba(0, 0, 0, .5); display: flex; align-items: center; justify-content: center; z-index: 50; }
  .dialog { width: 560px; max-width: calc(100vw - 32px); background: var(--panel); border: 1px solid var(--line); border-radius: 12px; padding: 18px 20px; display: flex; flex-direction: column; gap: 10px; box-shadow: 0 16px 48px rgba(0, 0, 0, .5); }
  h3 { margin: 0 0 4px; font-size: 15px; }
  label { display: grid; grid-template-columns: 120px 1fr; align-items: center; gap: 10px; font-size: 13px; color: var(--muted); }
  label input { width: 100%; }
  .windows { border-top: 1px solid var(--line); padding-top: 10px; }
  .list { display: flex; flex-wrap: wrap; gap: 8px; margin-top: 8px; max-height: 180px; overflow: auto; }
  .list button { display: flex; flex-direction: column; align-items: flex-start; gap: 2px; min-width: 150px; max-width: 240px; }
  .list small { color: var(--muted); font-size: 11px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; max-width: 220px; }
  .muted { color: var(--muted); font-size: 13px; }
  .bad { color: var(--bad); font-size: 13px; margin: 0; }
  footer { display: flex; justify-content: flex-end; gap: 10px; margin-top: 6px; }
</style>
```

- [ ] **Step 4: APP / macro category cards in Palette**

Change the existing `category === "app" || category === "macro"` branch to:

```svelte
    {:else if category === "app" || category === "macro"}
      {@const items = category === "app" ? apps : macros}
      {@const edit = category === "app" ? onEditApp : onEditMacro}
      {@const letter = category === "app" ? "A" : "M"}
      <div class="cards">
        {#each items as item}
          <div class="item lib">
            <button class="pick" onclick={() => (actionMode ? emitAction(item.action) : (draft = assignAction(draft, { library: { _0: item.id } })))}>
              <small>{letter}{item.slot}</small>{item.name}
              {#if category === "app"}<small class="sub">{(item.action as { application: { _0: { bundleIdentifier: string } } }).application._0.bundleIdentifier}</small>{/if}
            </button>
            {#if edit}<button class="edit" data-edit-app={category === "app" ? item.id : undefined} data-edit-macro={category === "macro" ? item.id : undefined} title={t("编辑")} onclick={() => edit?.(item.id)}>✎</button>{/if}
          </div>
        {/each}
        {#if edit}<button class="item new" data-role={category === "app" ? "new-app" : "new-macro"} onclick={() => edit?.(null)}>＋ {t(category === "app" ? "添加 APP" : "新建宏")}</button>{/if}
      </div>
```

Props gain `onEditApp?: (id: string | null) => void; onEditMacro?: (id: string | null) => void;`; `.item.lib` reuses the `.item.halo` styles (change the selector to `.item.halo, .item.lib`), `.sub { font-size: 10px; opacity: .7; }`. Delete the two "在本机构建里还没有的功能" lines. `i18n`: `"编辑 APP": "Edit app"`, `"添加 APP": "Add app"`, `"显示名称": "Display name"`, `"可执行文件路径": "Executable path"`, `"从当前打开的窗口选": "Pick from open windows"`, `"没有找到窗口": "No windows found"`, `"名称不能超过 200 字": "Name must be 200 characters or fewer"`, `"WM_CLASS 和路径至少填一个": "Fill in WM_CLASS or the path"`, `"应用最多 16 个": "At most 16 apps"`, `"删除": "Delete"`, `"保存": "Save"`, `"编辑": "Edit"`, `"新建宏": "New macro"`.

- [ ] **Step 5: Keymap wiring**

```ts
  import AppEditor from "../components/AppEditor.svelte";
  let appEditing = $state<{ id: string | null } | null>(null);
  function closeApp(savedId: string | null) {
    if (appEditing && appEditing.id === null && savedId) draft = assignAction(draft, { library: { _0: savedId } });
    appEditing = null;
  }
```

Template: `<Palette … onEditApp={(id) => (appEditing = { id })} {onEditMacro} />`, and before the `</div>` (`.keymap`), `{#if appEditing}<AppEditor bind:draft itemId={appEditing.id} onClose={closeApp} />{/if}`. `Keymap` props gain `onEditMacro?: (id: string | null) => void`. Is `assignAction` already imported? Add it if not.

- [ ] **Step 6: Run** `npm test && npm run check && npm run build`; after `cargo build --release -p halokey-app`, on hardware: APP category → Add app → the window list has the currently open windows → pick one and save → assign it to a key → pressing the key switches to that window.
- [ ] **Step 7: Commit** `git add -A ui && git commit -m "feat(ui): APP editor dialog with window picker; library cards in the palette"`.

---

### Task 6: Macro editor page + the palette's "Macro" category + routing

**Files:**
- Create: `ui/src/pages/MacroEditor.svelte`, `ui/src/model/macro.ts`
- Modify: `ui/src/App.svelte`, `ui/src/lib/i18n.ts`
- Test: `ui/src/model/__tests__/macro.test.ts`, `ui/src/pages/__tests__/macro-editor.test.svelte.ts`

**Interfaces:**
- `macro.ts`:
  - `type MacroStepKind = "keyboard" | "application" | "delay"`
  - `stepLabel(step: MacroStep, apps: NamedHostAction[]): string` (`⌃⇧T` / `切换到 Chrome` / `等待 0.3 秒`)
  - `macroProblems(name: string, steps: MacroStep[]): string[]` (name empty / longer than 80 characters; 0 steps / more than 32 steps; a wait outside 0.05–10 seconds; an empty keyboard step)
  - `moveStep(steps, i, delta)`, `removeStep(steps, i)`, `insertStep(steps, i, step)` (pure functions returning a new array)
- `MacroEditor` props: `{ draft: Draft (bindable); itemId: string | null; onClose: (savedId: string | null) => void }`. Layout: top bar (back / title / name `data-role="macro-name"`); left: step list (`li[data-step]`, each row has number / type icon / `stepLabel` / ↑↓✕, `data-role="step-up|step-down|step-remove"`); right: three "Add step" blocks:
  - Combo: `<ComboRecorder assignLabel={t("添加为步骤")} onAssign={(e) => add({ keyboard: { _0: e } })} />`, with a hint line above it, `t("录制时 halokey 窗口有焦点，设备注入的按键也会被录进来")`;
  - APP: buttons for the apps in the current action library (`data-add-app=<id>`; one click inserts an inline `application` step — macro steps cannot reference the action library, so the content is copied) + ad hoc picking from the window list (reusing `api.listWindows`, buttons `data-add-window=<class>`, inserting `{ application: { _0: { bundleIdentifier: class, path: exe, name: title || class } } }`);
  - Wait: number input `data-role="delay-seconds"` (default 0.3, step 0.05) + "Add wait" (`data-role="add-delay"`).
  - A new step goes after the currently selected step (at the end if none is selected); "Remove last step" button (`data-role="pop-step"`).
  - Bottom bar: delete macro (when editing an existing one; shows a message if referenced), cancel, save macro (`macroProblems` is empty → `upsertLibraryItem` with `slot = existing?.slot ?? nextSlot(map, "macro")`, with the message "At most 16 macros" when full).
- `App.svelte`: `page` gains `"macro"`, `openMacro(id)` / `closeMacro(savedId)` (after successful creation → assign `{ library: { _0: savedId } }` to `returnTo`), `<Keymap … onEditMacro={openMacro} />`.

- [ ] **Step 1: Write the failing tests**

`macro.test.ts`:

```ts
import { describe, it, expect } from "vitest";
import { stepLabel, macroProblems, moveStep, removeStep, insertStep } from "../macro";
import type { MacroStep } from "../keymap";

const kb: MacroStep = { keyboard: { _0: [{ type: 2, code: 0xe0 }, { type: 2, code: 0x17 }] } };
const ap: MacroStep = { application: { _0: { bundleIdentifier: "google-chrome", path: "", name: "Chrome" } } };
const dl: MacroStep = { delay: { _0: 0.3 } };

describe("macro model", () => {
  it("labels steps", () => {
    expect(stepLabel(kb, [])).toBe("⌃T");
    expect(stepLabel(ap, [])).toBe("切换到 Chrome");
    expect(stepLabel(dl, [])).toBe("等待 0.3 秒");
  });
  it("reports problems", () => {
    expect(macroProblems("", [])).toEqual(["Name must not be empty", "At least one step is required"]);
    expect(macroProblems("m", [{ delay: { _0: 0.01 } }])).toEqual(["The wait in step 1 must be 0.05–10 seconds"]);
    expect(macroProblems("m", [{ keyboard: { _0: [] } }])).toEqual(["Step 1 has no keys"]);
    expect(macroProblems("m", Array.from({ length: 33 }, () => dl))).toEqual(["At most 32 steps"]);
    expect(macroProblems("m", [kb, dl, ap])).toEqual([]);
  });
  it("moves, removes and inserts without mutating", () => {
    const steps = [kb, dl, ap];
    expect(moveStep(steps, 0, 1).map((s) => Object.keys(s)[0])).toEqual(["delay", "keyboard", "application"]);
    expect(moveStep(steps, 0, -1)).toBe(steps);
    expect(removeStep(steps, 1).length).toBe(2);
    expect(insertStep(steps, 1, dl).map((s) => Object.keys(s)[0])).toEqual(["keyboard", "delay", "delay", "application"]);
    expect(steps).toHaveLength(3);
  });
});
```

`macro-editor.test.svelte.ts`:

```ts
import { describe, it, expect, afterEach } from "vitest";
import { mount, unmount, flushSync } from "svelte";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import MacroEditor from "../MacroEditor.svelte";
import { initialDraft, loadSaved, type Draft } from "../../model/draft";
import type { HostKeymap } from "../../model/keymap";
import { setLang } from "../../lib/i18n";

const load = (): HostKeymap => JSON.parse(readFileSync(resolve(__dirname, "../../../../docs/examples/halo-menu.json"), "utf8"));
let app: ReturnType<typeof mount> | undefined;
afterEach(() => { if (app) unmount(app); app = undefined; document.body.innerHTML = ""; });
const buttons = () => [...document.querySelectorAll("button")] as HTMLButtonElement[];
const byText = (t: string) => buttons().find((b) => b.textContent?.trim() === t);
const tick = () => new Promise((r) => setTimeout(r, 0));
const setInput = (el: HTMLInputElement, v: string) => { el.value = v; el.dispatchEvent(new Event("input", { bubbles: true })); };
const key = (el: Element, code: string) => el.dispatchEvent(new KeyboardEvent("keydown", { code, bubbles: true, cancelable: true }));

describe("macro editor", () => {
  it("builds a macro from recorded keys, a window and a delay, then saves it", async () => {
    setLang("zh");
    const draft = $state<{ v: Draft }>({ v: loadSaved(initialDraft(), load()) });
    const closed: (string | null)[] = [];
    app = mount(MacroEditor, { target: document.body, props: { get draft() { return draft.v; }, set draft(d: Draft) { draft.v = d; }, itemId: null, onClose: (id: string | null) => closed.push(id) } });
    await tick(); flushSync();
    expect(document.body.textContent).toContain("设备注入的按键也会被录进来");
    byText("保存宏")!.click(); flushSync();
    expect(document.body.textContent).toContain("Name must not be empty");
    setInput(document.querySelector("input[data-role=macro-name]") as HTMLInputElement, "Open and type");
    (document.querySelector("button[data-add-window='google-chrome']") as HTMLButtonElement).click(); flushSync();
    setInput(document.querySelector("input[data-role=delay-seconds]") as HTMLInputElement, "0.5");
    (document.querySelector("[data-role=add-delay]") as HTMLButtonElement).click(); flushSync();
    const rec = document.querySelector("[data-role=combo-rec]")!;
    key(rec, "ControlLeft"); key(rec, "KeyT"); flushSync();
    (document.querySelector("[data-role=combo-assign]") as HTMLButtonElement).click(); flushSync();
    expect(document.querySelectorAll("li[data-step]")).toHaveLength(3);
    (document.querySelector("[data-role=pop-step]") as HTMLButtonElement).click(); flushSync();
    expect(document.querySelectorAll("li[data-step]")).toHaveLength(2);
    key(rec, "KeyA"); flushSync();
    (document.querySelector("[data-role=combo-assign]") as HTMLButtonElement).click(); flushSync();
    byText("保存宏")!.click(); flushSync();
    expect(closed).toHaveLength(1);
    const item = draft.v.map!.actionLibrary![0]!;
    expect(item.name).toBe("Open and type");
    expect(item.slot).toBe(0);
    expect(item.action).toEqual({ macro: { _0: [
      { application: { _0: { bundleIdentifier: "google-chrome", path: "/usr/bin/google-chrome", name: "Chrome" } } },
      { delay: { _0: 0.5 } },
      { keyboard: { _0: [{ type: 2, code: 0x04 }] } },
    ] } });
  });
  it("edits, reorders and refuses deleting a referenced macro", async () => {
    setLang("zh");
    let d = loadSaved(initialDraft(), load());
    const id = "55555555-5555-4555-8555-555555555555";
    d = { ...d, map: { ...d.map!, actionLibrary: [{ id, name: "Macro one", slot: 0, action: { macro: { _0: [{ delay: { _0: 0.3 } }, { keyboard: { _0: [{ type: 2, code: 0x28 }] } }] } } }] } };
    d = { ...d, map: { ...d.map!, controls: d.map!.controls.map((c, i) => (i === 1 ? { ...c, longPressAction: { library: { _0: id } } } : c)) } };
    const draft = $state<{ v: Draft }>({ v: d });
    app = mount(MacroEditor, { target: document.body, props: { get draft() { return draft.v; }, set draft(dd: Draft) { draft.v = dd; }, itemId: id, onClose: () => {} } });
    await tick(); flushSync();
    expect((document.querySelector("input[data-role=macro-name]") as HTMLInputElement).value).toBe("Macro one");
    ([...document.querySelectorAll("[data-role=step-down]")][0] as HTMLButtonElement).click(); flushSync();
    expect(document.querySelectorAll("li[data-step]")[0]!.textContent).toContain("Enter");
    byText("删除宏")!.click(); flushSync();
    expect(document.body.textContent).toContain("中间按键 › 长按");
  });
});
```

- [ ] **Step 2: Run and confirm they fail** → neither file finds its module.

- [ ] **Step 3: `macro.ts`**

```ts
import type { MacroStep, NamedHostAction, ApplicationTarget, KeyEntry } from "./keymap";
import { entriesLabel } from "./labels";
import { t, lang } from "../lib/i18n";

export type MacroStepKind = "keyboard" | "application" | "delay";
export const stepKind = (s: MacroStep): MacroStepKind => Object.keys(s)[0] as MacroStepKind;

export function stepLabel(step: MacroStep, _apps: NamedHostAction[]): string {
  if ("keyboard" in step) return entriesLabel((step as { keyboard: { _0: KeyEntry[] } }).keyboard._0);
  if ("application" in step) return `${t("切换到")} ${(step as { application: { _0: ApplicationTarget } }).application._0.name}`;
  const s = (step as { delay: { _0: number } }).delay._0;
  return lang() === "en" ? `Wait ${s} s` : `等待 ${s} 秒`;
}

export function macroProblems(name: string, steps: MacroStep[]): string[] {
  const p: string[] = [];
  const n = name.trim();
  if (!n) p.push("Name must not be empty"); else if ([...n].length > 80) p.push("Name must be 80 characters or fewer");
  if (!steps.length) p.push("At least one step is required");
  if (steps.length > 32) { p.push("At most 32 steps"); return p; }
  steps.forEach((s, i) => {
    if ("delay" in s) { const d = (s as { delay: { _0: number } }).delay._0; if (!Number.isFinite(d) || d < 0.05 || d > 10) p.push(`The wait in step ${i + 1} must be 0.05–10 seconds`); }
    if ("keyboard" in s && !(s as { keyboard: { _0: KeyEntry[] } }).keyboard._0.length) p.push(`Step ${i + 1} has no keys`);
  });
  return p;
}

export function moveStep(steps: MacroStep[], i: number, delta: -1 | 1): MacroStep[] {
  const j = i + delta;
  if (j < 0 || j >= steps.length) return steps;
  const out = steps.slice();
  [out[i], out[j]] = [out[j]!, out[i]!];
  return out;
}
export const removeStep = (steps: MacroStep[], i: number): MacroStep[] => steps.filter((_, k) => k !== i);
export const insertStep = (steps: MacroStep[], at: number, step: MacroStep): MacroStep[] => [...steps.slice(0, at), step, ...steps.slice(at)];
```

(The `macroProblems` messages are data strings that do not go through `t()`; as with `haloProblems`, structured i18n is left for phase 5.)

- [ ] **Step 4: `MacroEditor.svelte`**

```svelte
<script lang="ts">
  import { onMount } from "svelte";
  import { t } from "../lib/i18n";
  import { api, type WindowInfo } from "../lib/tauri";
  import ComboRecorder from "../components/ComboRecorder.svelte";
  import { stepLabel, stepKind, macroProblems, moveStep, removeStep, insertStep } from "../model/macro";
  import { newUuid, nextSlot, upsertLibraryItem, deleteLibraryItem, libraryItems, type Draft } from "../model/draft";
  import type { MacroStep, NamedHostAction, ApplicationTarget, KeyEntry } from "../model/keymap";

  let { draft = $bindable(), itemId, onClose }: { draft: Draft; itemId: string | null; onClose: (savedId: string | null) => void } = $props();
  // svelte-ignore state_referenced_locally
  const existing = itemId ? (draft.map?.actionLibrary ?? []).find((i) => i.id === itemId) ?? null : null;
  const initialSteps: MacroStep[] = existing && "macro" in existing.action ? JSON.parse(JSON.stringify((existing.action as { macro: { _0: MacroStep[] } }).macro._0)) : [];
  let name = $state(existing?.name ?? "");
  let steps = $state<MacroStep[]>(initialSteps);
  let selected = $state<number | null>(null);
  let delay = $state(0.3);
  let windows = $state<WindowInfo[]>([]);
  let listError = $state("");
  let problems = $state<string[]>([]);
  let blocked = $state<string[]>([]);
  const apps = $derived(draft.map ? libraryItems(draft.map, "application") : []);
  const ICON: Record<string, string> = { keyboard: "⌨", application: "▣", delay: "⏱" };
  onMount(async () => { try { const r = await api.listWindows(); windows = r.windows; listError = r.error ?? ""; } catch (e) { listError = String(e); } });

  function add(step: MacroStep) {
    const at = selected === null ? steps.length : selected + 1;
    steps = insertStep(steps, at, step);
    selected = at;
    problems = [];
  }
  const addApp = (a: NamedHostAction) => add({ application: { _0: JSON.parse(JSON.stringify((a.action as { application: { _0: ApplicationTarget } }).application._0)) } });
  const addWindow = (w: WindowInfo) => add({ application: { _0: { bundleIdentifier: w.class, path: w.exe, name: w.title || w.class } } });
  const addKeys = (entries: KeyEntry[]) => add({ keyboard: { _0: entries } });
  function pop() { if (!steps.length) return; steps = removeStep(steps, steps.length - 1); selected = steps.length ? Math.min(selected ?? 0, steps.length - 1) : null; }
  function save() {
    problems = macroProblems(name, steps);
    if (problems.length) return;
    const id = existing?.id ?? newUuid();
    const slot = existing?.slot ?? nextSlot(draft.map!, "macro");
    if (slot === null) { problems = [t("宏最多 16 个")]; return; }
    draft = upsertLibraryItem(draft, { id, name: name.trim(), slot, action: { macro: { _0: steps } } });
    onClose(id);
  }
  function remove() {
    if (!existing) return;
    const r = deleteLibraryItem(draft, existing.id);
    if (r.blockedBy.length) { blocked = r.blockedBy; return; }
    draft = r.draft; onClose(null);
  }
</script>

<div class="page">
  <header>
    <button class="back" onclick={() => onClose(null)} title={t("返回")}>←</button>
    <h2>{existing ? t("编辑宏") : t("新建宏")}</h2>
    <input data-role="macro-name" placeholder={t("宏名称")} bind:value={name} />
  </header>
  <section class="body">
    <div class="steps">
      <div class="muted">{t("步骤")} ({steps.length}/32)<button class="small" data-role="pop-step" disabled={!steps.length} onclick={pop}>{t("清空最后一步")}</button></div>
      <ol>
        {#each steps as s, i}
          <li data-step={i} class:on={i === selected}>
            <button class="row" onclick={() => (selected = i)}><span class="n">{i + 1}</span><span class="ic">{ICON[stepKind(s)]}</span><span class="lbl">{stepLabel(s, apps)}</span></button>
            <span class="ops">
              <button data-role="step-up" disabled={i === 0} onclick={() => { steps = moveStep(steps, i, -1); selected = i - 1; }}>↑</button>
              <button data-role="step-down" disabled={i === steps.length - 1} onclick={() => { steps = moveStep(steps, i, 1); selected = i + 1; }}>↓</button>
              <button data-role="step-remove" onclick={() => { steps = removeStep(steps, i); selected = null; }}>✕</button>
            </span>
          </li>
        {/each}
      </ol>
      {#if !steps.length}<p class="muted">{t("右边添加步骤；新步骤插在选中步骤之后")}</p>{/if}
    </div>
    <div class="adders">
      <h4>⌨ {t("组合键")}</h4>
      <p class="muted warn">{t("录制时 halokey 窗口有焦点，设备注入的按键也会被录进来")}</p>
      <ComboRecorder assignLabel={t("添加为步骤")} onAssign={addKeys} />
      <h4>▣ APP</h4>
      <div class="cards">
        {#each apps as a}<button data-add-app={a.id} onclick={() => addApp(a)}>A{a.slot} {a.name}</button>{/each}
        {#each windows as w}<button data-add-window={w.class} onclick={() => addWindow(w)}><b>{w.class}</b><small>{w.title}</small></button>{/each}
        {#if listError}<span class="muted">{listError}</span>{/if}
      </div>
      <h4>⏱ {t("等待")}</h4>
      <div class="delay"><input type="number" data-role="delay-seconds" min="0.05" max="10" step="0.05" bind:value={delay} /> {t("秒")} <button data-role="add-delay" onclick={() => add({ delay: { _0: Number(delay) } })}>{t("添加等待")}</button></div>
    </div>
  </section>
  <footer>
    {#if problems.length}<span class="bad">{problems.join("; ")}</span>{/if}
    {#if blocked.length}<span class="bad">{t("被以下位置引用，无法删除")}: {blocked.join(", ")}</span>{/if}
    {#if existing}<button onclick={remove}>{t("删除宏")}</button>{/if}
    <button onclick={() => onClose(null)}>{t("取消")}</button>
    <button class="primary" onclick={save}>{t("保存宏")}</button>
  </footer>
</div>

<style>
  .page { display: flex; flex-direction: column; min-height: 100%; }
  header { display: flex; align-items: center; gap: 14px; padding: 12px 22px; border-bottom: 1px solid var(--line); }
  header h2 { margin: 0; font-size: 16px; } header input { flex: 0 0 260px; }
  .back { background: none; font-size: 18px; padding: 2px 8px; }
  .body { display: grid; grid-template-columns: 1fr 1fr; gap: 24px; padding: 16px 22px; align-items: start; }
  ol { list-style: none; margin: 8px 0 0; padding: 0; display: flex; flex-direction: column; gap: 6px; }
  li { display: flex; align-items: center; gap: 6px; background: var(--card); border-radius: 10px; padding: 4px 8px 4px 4px; border: 1px solid transparent; }
  li.on { border-color: var(--accent); }
  .row { flex: 1; display: flex; align-items: center; gap: 10px; background: none; text-align: left; }
  .n { color: var(--muted); font-family: var(--mono); width: 22px; } .ic { width: 20px; text-align: center; color: var(--muted); }
  .lbl { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .ops { display: flex; gap: 4px; } .ops button { padding: 2px 8px; }
  .adders h4 { margin: 14px 0 6px; font-size: 13px; color: var(--muted); }
  .cards { display: flex; flex-wrap: wrap; gap: 8px; }
  .cards button { display: flex; flex-direction: column; align-items: flex-start; gap: 2px; }
  .cards small { color: var(--muted); font-size: 11px; }
  .delay { display: flex; align-items: center; gap: 8px; } .delay input { width: 90px; }
  .small { padding: 2px 8px; font-size: 12px; margin-left: 8px; }
  .muted { color: var(--muted); font-size: 13px; } .warn { margin: 0 0 8px; }
  footer { display: flex; justify-content: flex-end; align-items: center; gap: 10px; padding: 12px 22px; border-top: 1px solid var(--line); background: var(--bg); }
  .bad { color: var(--bad); margin-right: auto; font-size: 13px; }
</style>
```

Add to `i18n`: `"编辑宏": "Edit macro"`, `"宏名称": "Macro name"`, `"步骤": "Steps"`, `"清空最后一步": "Remove last step"`, `"右边添加步骤；新步骤插在选中步骤之后": "Add steps on the right; new steps go after the selected one"`, `"录制时 halokey 窗口有焦点，设备注入的按键也会被录进来": "While recording, keys injected by the device into this focused window are captured too"`, `"添加为步骤": "Add as step"`, `"等待": "Wait"`, `"添加等待": "Add wait"`, `"宏最多 16 个": "At most 16 macros"`, `"删除宏": "Delete macro"`, `"保存宏": "Save macro"`.

- [ ] **Step 5: `App.svelte` routing**

Add `"macro"` to the `page` type; reuse the halo's `editing` structure:

```ts
  let editing = $state<{ kind: "halo" | "macro"; id: string | null; wasNew: boolean; returnTo: Selection } | null>(null);
  function openHalo(id: string | null) { editing = { kind: "halo", id, wasNew: id === null, returnTo: draft.selection }; page = "halo"; }
  function openMacro(id: string | null) { editing = { kind: "macro", id, wasNew: id === null, returnTo: draft.selection }; page = "macro"; }
  function closeEditor(savedId: string | null) {
    if (editing?.wasNew && savedId) {
      const action = editing.kind === "halo" ? { halo: { _0: savedId } } : { library: { _0: savedId } };
      draft = assignAction(select(draft, editing.returnTo), action);
    }
    editing = null; page = "keymap";
  }
```

Template: `{:else if page === "macro"}<MacroEditor bind:draft itemId={editing?.id ?? null} onClose={closeEditor} />`; the halo branch uses `closeEditor` instead; `<Keymap … onEditHalo={openHalo} onEditMacro={openMacro} />`; `TopBar page={page === "keymap" || page === "halo" || page === "macro" ? "keymap" : page}`.

- [ ] **Step 6: Run** `npm test && npm run check && npm run build`; go through creating a macro once in the browser.
- [ ] **Step 7: Commit** `git add -A ui && git commit -m "feat(ui): macro editor page with recorded keys, apps and waits"`.

---

### Task 7: Documentation + hardware checklist

**Files:**
- Modify: `docs/03-config-format.md`, `docs/03-config-format.zh.md`, `docs/01-architecture.md`, `docs/01-architecture.zh.md`

- [ ] **Step 1: Documentation**

Append a paragraph to the end of `docs/03-config-format.md` §3 (Entries and actions):

```markdown
The settings window edits `actionLibrary` through the APP and Macro editors (the APP editor can pick WM_CLASS / executable from the current X11 windows via `list_windows`), and records key combinations from the real keyboard (modifiers `0xE0–0xE7` first, then the main key). Macro steps copy the application inline; they never reference the library.
```

Counterpart in the Chinese version:

```markdown
设置窗口通过 APP 编辑器与宏编辑器维护 `actionLibrary`（APP 编辑器可借 `list_windows` 从当前 X11 窗口里挑 WM_CLASS / 可执行文件），组合键从真实键盘录制（修饰键 `0xE0–0xE7` 在前、主键在后）。宏步骤内联复制应用，不引用功能库。
```

Append to the end of milestone 4 (Halo overlay) in `docs/01-architecture.md` "**Combo recording, APP and macro editors 2026-10-18** (phase 4).", and in the Chinese version "**组合键录制、APP 与宏编辑器 2026-10-18**（第 4 期）。".

- [ ] **Step 2: Full check** `python3 tools/check_docs.py && cd ui && npm test && npm run check && npm run build && cd .. && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace && cargo build --release -p halokey-app`.

- [ ] **Step 3: Hardware checklist (this machine, GNOME/X11, record each item in the commit message)**

1. Combo: select "Top key › Press" → Combo → click the recorder and press `Ctrl+Shift+T` → the card shows `⌃⇧T` → save → in Chrome, pressing key 1 reopens the closed tab.
2. Manual combo: check "Left Super" + main key `Space` (or any other) → assign → card `⌘Space`.
3. Unsupported key: press a media key (volume key) in the recorder → the message "That key is not supported", and the state does not change.
4. APP: APP category → Add app → the window list shows the current windows (including Chrome / the terminal) → pick Chrome and save → it is automatically assigned to the current gesture → save locally → pressing the key switches to Chrome; press it again (Chrome already in front) and check that the behavior is the same as in phase 2.
5. APP filled in by hand: fill in only the name and the path `/usr/bin/gnome-text-editor` → save → the key can launch / switch to it.
6. Macro: create the macro "Open and type": pick the text editor from the window list → wait 0.5 → record `Ctrl+N` → wait 0.3 → record `h`, `i` (two steps) → save → assign to the knob press → save locally → press the knob: the editor opens a new document and types hi.
7. Edit the macro: move the first step down, delete a step, save; trigger it again and see the order change.
8. Delete protection: delete a referenced APP / macro → a message shows where it is referenced; it can be deleted after the references are cleared.
9. The limit of 16: keep adding up to the 17th APP → the message "At most 16 apps".
10. English interface: the text of the three categories, two editors and the recorder is all in English (except validation messages, phase 5).

- [ ] **Step 4: Commit and push**

```bash
git add -A && git commit -m "docs: action-library editors and combo recording; phase 4 complete

Co-Authored-By: Claude Fable 5.1 <noreply@anthropic.com>" && git push origin main
```

---

## Self-check record

- Spec coverage: §4.4 combo (record 4 modifiers + 1 main key + "Assign combo", manual checkboxes + main key) → Tasks 1, 3; APP cards `A0 A1…` (name + WM_CLASS), "Add app" editor (name, WM_CLASS, path, pick from the window list) → Tasks 4, 5; macro cards `M0…`, "New macro" editor (APP / wait / combo, move up and down, delete, recording mode) → Task 6; §8 `list_windows` → Task 4; §12 phase 4 scope.
- Type consistency: `usageFromCode / comboEntries / isModifier / MODIFIER_USAGES` (Task 1) have the same names in Task 3; `newUuid / nextSlot / upsertLibraryItem / deleteLibraryItem / libraryReferences / libraryItems` (Task 2) have the same names in Tasks 5, 6; `WindowInfo { class, instance, title, exe }` has the same shape in Rust / TS (under camelCase the field names are already single lowercase words); `api.listWindows()` returning `{ windows, error }` is used in both Tasks 5, 6; `onAssign / assignLabel` of `ComboRecorder` (Task 3) have the same names in Task 6; `onEditApp / onEditMacro` of `Palette` (Task 5) have the same names in Keymap / App.
- The five Review Focus items: 1 → Task 1 `Unidentified / MediaPlayPause → null` + Task 3 recorder test; 2 → Task 2 `deleteLibraryItem` + Task 5 / 6 delete tests; 3 → Task 2 `nextSlot → null` test + Task 5 / 6 messages (hardware checklist item 9); 4 → Task 4 `error` field + in Task 5, saving still works when the mock has no windows (the second case, filled in by hand); 5 → Task 6 text test + "Remove last step".
- Parts without automated tests: the X11 `list_windows` itself (needs an X connection) — hardware checklist item 4; record per the Ruling during execution.

## Filled in after execution

- 2026-10-18, this machine, GNOME/X11: hardware checklist items 1–10 all passed (tested by the user: combo recording / manual combo / unsupported key message / adding an APP from the window list and switching / launching by hand-entered path / macro "Open and type" / changing the order when editing a macro / delete protection / the limit of 16 / English interface).
- For the rulings during execution and the fixes after review (name limit 80, Wayland reason, `spawn_blocking`), see the commit messages of commits 92d6fc9..46c8593; minor review items not fixed: i18n of macro validation messages (phase 5), wrong mapping of Flatpak `_NET_WM_PID`, clearing the wait input gives 0, full-width punctuation does not go through t(), raw X connection errors are not localized, the launcher does not fall back to gtk-launch when spawn fails.
