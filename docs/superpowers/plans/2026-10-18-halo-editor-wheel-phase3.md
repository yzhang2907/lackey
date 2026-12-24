# Halo editor + segmented wheel · Phase 3 implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Create / edit / delete halo menus on the keymap page (a full-page editor: ring preview + slot list + the reused keycode palette), replace the on-screen wheel with a Surface Dial style segmented ring, and make its position, size and timeout configurable.

**Architecture:** A halo is just an entry of `halos[]` in the keymap file, and all editing goes through the in-memory draft (with a few new pure reducers); saving still goes through `validate_keymap` → `save_keymap`. The content of the wheel window is driven by the existing runtime events (`haloShow / haloSelect / haloHide`); this phase only replaces the rendering component and lets Rust adjust the window size and position according to the settings; the timeout is sent through the new `Command::SetHaloTimeout`. App preferences go into `settings.json` (new `halo` section) and are written through the generic `set_settings(patch)` command.

**Tech Stack:** Svelte 5 + TypeScript + vitest (`ui/`), Rust (`crates/runtime`, `apps/halokey`), Tauri 2 window API (`set_size` / `set_position` / `center`).

**Spec:** `docs/superpowers/specs/2026-10-17-settings-ui-redesign-design.md` §4.4 halo category, §5.1 editor, §5.2 wheel overlay window, §6 "Halo wheel" card, §7 `settings.json`, §8 `get_settings / set_settings`, §12 phase 3.

## Global Constraints

- The halo validation rules do not change (Rust `Halo::validate`): id and name are non-empty and ≤ 80 characters, 1–8 options, every option label is non-empty, the action cannot be `library` or `momentaryLayer`; a referenced halo must exist. The frontend editor makes the same checks with readable messages when saving a halo, and Rust remains the last gate.
- Wheel size: small / medium / large = outer diameter 280 / 360 / 440 px, inner diameter about 60%; N equal wedges are arranged clockwise starting from 12 o'clock; the highlighted wedge is filled with the accent color; the center circle shows the name of the highlighted item; the hint at the bottom is "Turn the knob to choose · press to confirm · any key to cancel".
- Position: around the mouse pointer (default) or screen center; the timeout defaults to 4 seconds, with 2 / 4 / 6 / 10 to choose from.
- Shape of `settings.json` (§7): `{ "idleMinutes": 5, "halo": { "position": "pointer", "timeoutSeconds": 4, "size": "medium" } }`; `language / theme / closeToTray` are left for phase 5; missing fields use defaults, and old files are read as usual.
- `options` in the config contains only valid items, in slot order; empty slots are not written to the file.
- Interface text is Chinese through `t()`, with the English table kept in sync; at the end of every task `npm test`, `npm run check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` and `python3 tools/check_docs.py` are all green; commits are in English, ending with `Co-Authored-By: Claude Fable 5.1 <noreply@anthropic.com>`.
- Add no dependencies.
- Debugging: `cd ui && npm run dev` + `cargo run -p halokey-app`; release: `cargo build --release -p halokey-app` after `npm run build` (`build.rs` tracks `ui/dist`). The wheel window can be viewed in a browser at `http://localhost:5177/halo.html` (the mock pushes a fake `haloShow` every 6 seconds).

## Review Focus

1. **Deleting a halo still referenced by a gesture or another halo**: the file must not end up in a state that Rust rejects (`MissingHalo`). → Task 1: `deleteHalo` refuses and returns the places that reference it; the editor shows "Referenced by X, cannot delete".
2. **Choosing the halo itself as the action of one of its slots in the editor (a halo nested in itself)**: this would loop forever. → Task 1 `haloActionAllowed` + the Task 3 palette hides the halo being edited in the halo category.
3. **Clicking "Save halo" with all 8 slots empty**: Rust would reject it (at least 1 item); the editor must stop it first and show a message. → Task 2 `haloProblems` test.
4. **A wheel with only 1 or 2 options**: the wedges must still be drawn correctly (1 = full ring), and choosing / confirming must not crash. → The Task 4 `wedgePath` tests cover n=1, 2, 8.
5. **An old `settings.json` without a `halo` section**: defaults are read, and `idleMinutes` is not lost on writing back. → Task 5 Rust unit test `settings_merge_keeps_unknown_and_defaults`.

---

## File structure

```
ui/src/model/draft.ts                 upsertHalo / deleteHalo / haloReferences / haloActionAllowed / newHaloId
ui/src/model/halo.ts                  slot model for the editor: Slot, slotsFrom(halo), haloFrom(slots), haloProblems
ui/src/model/__tests__/halo.test.ts   + additions to draft.test.ts
ui/src/components/Palette.svelte      new mode="action" + onAction + excludeHalo + onEditHalo (new / edit entries)
ui/src/components/RingPreview.svelte  SVG 8-slot ring preview (editor)
ui/src/components/HaloWheel.svelte    wheel overlay window rendering (replaces HaloBubbles)
ui/src/lib/wedge.ts                   wedgePath(n, i, outer, inner) pure function (shared by preview and wheel)
ui/src/pages/HaloEditor.svelte        full-page editor
ui/src/App.svelte                     page routing gains "halo" (editing: id | null, returnTo)
ui/src/pages/Keymap.svelte            pass onEditHalo upwards
ui/src/pages/Settings.svelte          "Halo wheel" card (position / timeout / size)
ui/src/lib/tauri.ts                   AppSettings.halo, api.setSettings, haloShow event carries size
ui/src/halo.ts                        mount HaloWheel
crates/runtime/src/lib.rs             Config.halo_timeout, Command::SetHaloTimeout
apps/halokey/src/main.rs              AppSettings.halo, set_settings(patch), HaloShow adjusts the window according to the settings
docs/03-config-format.md (+zh)        §4 halo: add the sentence "the editor writes only valid options"
```

---

### Task 1: Draft reducer — adding, deleting and changing halos, and the reference check

**Files:**
- Modify: `ui/src/model/draft.ts`
- Test: `ui/src/model/__tests__/draft.test.ts`

**Interfaces:**
- Produces:
  - `newHaloId(map: HostKeymap): string` (`halo-1`, `halo-2`… takes the first unused one)
  - `upsertHalo(d: Draft, halo: Halo): Draft` (replace or append by `id`; marks dirty)
  - `haloReferences(map: HostKeymap, id: string): string[]` (list of descriptions: `"顶部按键 › 长按"`, `"Layer 1 · 中间按键 › 单击"`, `"光环「Main menu」槽位 7"`)
  - `deleteHalo(d: Draft, id: string): { draft: Draft; blockedBy: string[] }` (does not change the draft when there are references)
  - `haloActionAllowed(action: HostAction, editingId: string | null): boolean` (forbids `library`, `momentaryLayer`, and `halo` pointing to itself)

- [ ] **Step 1: Write the failing tests (append to `draft.test.ts`)**

```ts
import { newHaloId, upsertHalo, deleteHalo, haloReferences, haloActionAllowed } from "../draft";
// … goes into the import list at the top of the file

describe("draft halos", () => {
  const loadHalo = (): HostKeymap => JSON.parse(readFileSync(resolve(__dirname, "../../../../docs/examples/halo-menu.json"), "utf8"));
  it("allocates ids and upserts", () => {
    let d = loadSaved(initialDraft(), loadHalo());
    expect(newHaloId(d.map!)).toBe("halo-1");
    d = upsertHalo(d, { id: "halo-1", name: "New", options: [{ label: "A", action: { keyboard: { _0: [{ type: 2, code: 4 }] } } }] });
    expect(d.dirty).toBe(true);
    expect(d.map!.halos!.map((h) => h.id)).toEqual(["main", "more", "halo-1"]);
    expect(newHaloId(d.map!)).toBe("halo-2");
    d = upsertHalo(d, { id: "main", name: "Renamed", options: d.map!.halos![0]!.options });
    expect(d.map!.halos![0]!.name).toBe("Renamed");
    expect(d.map!.halos).toHaveLength(3);
  });
  it("lists references and refuses to delete a referenced halo", () => {
    const m = loadHalo();
    expect(haloReferences(m, "main")).toEqual(["旋钮按下 › 单击"]);
    expect(haloReferences(m, "more")).toEqual(["光环「Main menu」槽位 7"]);
    let d = loadSaved(initialDraft(), m);
    const r = deleteHalo(d, "more");
    expect(r.blockedBy).toEqual(["光环「Main menu」槽位 7"]);
    expect(r.draft.map!.halos).toHaveLength(2);
    expect(r.draft.dirty).toBe(false);
    d = upsertHalo(d, { id: "halo-1", name: "Orphan", options: [{ label: "x", action: { keyboard: { _0: [{ type: 2, code: 4 }] } } }] });
    const r2 = deleteHalo(d, "halo-1");
    expect(r2.blockedBy).toEqual([]);
    expect(r2.draft.map!.halos!.map((h) => h.id)).toEqual(["main", "more"]);
  });
  it("finds references inside layers", () => {
    let d = loadSaved(initialDraft(), loadHalo());
    d = assignAction(select(d, { layer: 2, index: 1, gesture: "long" }), { halo: { _0: "more" } });
    expect(haloReferences(d.map!, "more")).toEqual(["光环「Main menu」槽位 7", "Layer 2 · 中间按键 › 长按"]);
  });
  it("blocks self-reference, library and layer actions in halo options", () => {
    expect(haloActionAllowed({ halo: { _0: "x" } }, "x")).toBe(false);
    expect(haloActionAllowed({ halo: { _0: "y" } }, "x")).toBe(true);
    expect(haloActionAllowed({ library: { _0: "a" } }, null)).toBe(false);
    expect(haloActionAllowed({ momentaryLayer: { _0: 1 } }, null)).toBe(false);
    expect(haloActionAllowed({ pointerMove: { _0: { dx: 1, dy: 0 } } }, null)).toBe(true);
  });
});
```

- [ ] **Step 2: Run and confirm they fail** — `cd ui && npx vitest run src/model/__tests__/draft.test.ts` → the new cases fail (the functions do not exist).

- [ ] **Step 3: Implement (append to `draft.ts`)**

```ts
import type { Halo } from "./keymap";
import { CONTROL_NAMES } from "./labels";

// ---- Halos ----

export function newHaloId(map: HostKeymap): string {
  const used = new Set((map.halos ?? []).map((h) => h.id));
  for (let i = 1; ; i++) if (!used.has(`halo-${i}`)) return `halo-${i}`;
}

export function upsertHalo(d: Draft, halo: Halo): Draft {
  if (!d.map) return d;
  const map = clone(d.map);
  map.halos ??= [];
  const i = map.halos.findIndex((h) => h.id === halo.id);
  if (i >= 0) map.halos[i] = clone(halo); else map.halos.push(clone(halo));
  return { ...d, map, dirty: true };
}

const GESTURE_NAME = { press: "单击", double: "双击", long: "长按" } as const;

/** Who uses this halo: gesture actions of the base layer / each layer, and slots of other halos. */
export function haloReferences(map: HostKeymap, id: string): string[] {
  const refs: string[] = [];
  const isRef = (a: HostAction | null | undefined) => !!a && "halo" in a && (a as { halo: { _0: string } }).halo._0 === id;
  const scan = (controls: ControlActionMap[], prefix: string) => {
    for (const c of controls) {
      const name = CONTROL_NAMES[c.index] ?? `Control ${c.index}`;
      if (isRef(c.pressAction)) refs.push(`${prefix}${name} › ${GESTURE_NAME.press}`);
      if (isRef(c.doublePressAction)) refs.push(`${prefix}${name} › ${GESTURE_NAME.double}`);
      if (isRef(c.longPressAction)) refs.push(`${prefix}${name} › ${GESTURE_NAME.long}`);
    }
  };
  scan(map.controls, "");
  for (const h of map.halos ?? []) h.options.forEach((o, i) => { if (isRef(o.action)) refs.push(`光环「${h.name}」槽位 ${i + 1}`); });
  for (const l of map.layers ?? []) scan(l.controls, `Layer ${l.id} · `);
  return refs;
}

export function deleteHalo(d: Draft, id: string): { draft: Draft; blockedBy: string[] } {
  if (!d.map) return { draft: d, blockedBy: [] };
  const blockedBy = haloReferences(d.map, id);
  if (blockedBy.length) return { draft: d, blockedBy };
  const map = clone(d.map);
  map.halos = (map.halos ?? []).filter((h) => h.id !== id);
  if (!map.halos.length) delete map.halos;
  return { draft: { ...d, map, dirty: true }, blockedBy: [] };
}

/** Actions allowed for a halo option: no reference to the action library, no layer switch, no nesting itself (consistent with Rust Halo::validate). */
export function haloActionAllowed(action: HostAction, editingId: string | null): boolean {
  if ("library" in action || "momentaryLayer" in action) return false;
  if ("halo" in action && (action as { halo: { _0: string } }).halo._0 === editingId) return false;
  return true;
}
```

Order of `haloReferences`: base layer → other halos → each layer (the tests assert this order).

- [ ] **Step 4: Run the tests** → `npx vitest run` all green, `npm run check` 0 errors.
- [ ] **Step 5: Commit** `git add ui && git commit -m "feat(ui): halo upsert, delete with reference check, and option-action rules"` (with Co-Authored-By).

---

### Task 2: Editor slot model + wedge geometry (pure functions)

**Files:**
- Create: `ui/src/model/halo.ts`, `ui/src/lib/wedge.ts`
- Test: `ui/src/model/__tests__/halo.test.ts`, `ui/src/lib/__tests__/wedge.test.ts`

**Interfaces:**
- `halo.ts`:
  - `type Slot = { label: string; action: HostAction | null }`
  - `slotsFrom(halo: Halo | null): Slot[]` (always 8; `null` = all empty)
  - `haloFrom(id: string, name: string, slots: Slot[]): Halo` (takes only slots with a non-empty `action`, keeping the order)
  - `haloProblems(name: string, slots: Slot[]): string[]` (readable messages: name empty / longer than 80 characters, no options at all, slot N has an action but no name / a name longer than 80 characters)
  - `moveSlot(slots, from, delta: -1 | 1): Slot[]`, `clearSlot(slots, i): Slot[]`
- `wedge.ts`: `wedgePath(n: number, i: number, outer: number, inner: number, cx = 0, cy = 0): string` (SVG path; n=1 draws the full ring with two arcs), `wedgeCenter(n, i, r, cx = 0, cy = 0): { x: number; y: number }` (label position, radius r).

- [ ] **Step 1: Write the failing tests**

`ui/src/model/__tests__/halo.test.ts`:

```ts
import { describe, it, expect } from "vitest";
import { slotsFrom, haloFrom, haloProblems, moveSlot, clearSlot } from "../halo";
import type { Halo } from "../keymap";

const kb = (c: number) => ({ keyboard: { _0: [{ type: 2, code: c }] } });

describe("halo editor model", () => {
  it("expands to 8 slots and collapses back to valid options in order", () => {
    const h: Halo = { id: "x", name: "N", options: [{ label: "a", action: kb(4) }, { label: "b", action: kb(5) }] };
    const slots = slotsFrom(h);
    expect(slots).toHaveLength(8);
    expect(slots[1]).toEqual({ label: "b", action: kb(5) });
    expect(slots[7]).toEqual({ label: "", action: null });
    const moved = moveSlot(slots, 1, 1);
    expect(moved[2]!.label).toBe("b");
    expect(moved[1]!.action).toBeNull();
    expect(haloFrom("x", "N", moved).options.map((o) => o.label)).toEqual(["a", "b"]);
    expect(clearSlot(moved, 0)[0]).toEqual({ label: "", action: null });
    expect(slotsFrom(null).every((s) => s.action === null)).toBe(true);
  });
  it("reports problems", () => {
    const empty = slotsFrom(null);
    expect(haloProblems("", empty)).toEqual(["Name must not be empty", "At least one option is required"]);
    const s = slotsFrom(null); s[2] = { label: " ", action: kb(4) };
    expect(haloProblems("Main menu", s)).toEqual(["Slot 3 has an action but no name"]);
    expect(haloProblems("x".repeat(81), [{ label: "a", action: kb(4) }, ...empty.slice(1)])).toEqual(["Name must be 80 characters or fewer"]);
    expect(haloProblems("ok", [{ label: "a", action: kb(4) }, ...empty.slice(1)])).toEqual([]);
  });
});
```

`ui/src/lib/__tests__/wedge.test.ts`:

```ts
import { describe, it, expect } from "vitest";
import { wedgePath, wedgeCenter } from "../wedge";

describe("wedge geometry", () => {
  it("places the first wedge centred on 12 o'clock and goes clockwise", () => {
    const c0 = wedgeCenter(8, 0, 100);
    expect(Math.abs(c0.x)).toBeLessThan(1e-9);
    expect(c0.y).toBeCloseTo(-100);
    const c2 = wedgeCenter(8, 2, 100);
    expect(c2.x).toBeCloseTo(100);
    expect(Math.abs(c2.y)).toBeLessThan(1e-9);
  });
  it("draws a full ring for a single option and valid arcs for two", () => {
    const one = wedgePath(1, 0, 100, 60);
    expect(one.startsWith("M")).toBe(true);
    expect((one.match(/A/g) ?? []).length).toBe(4);
    const two = wedgePath(2, 1, 100, 60);
    expect(two).toContain("A 100 100 0 0 1");
    expect(two).toContain("A 60 60 0 0 0");
    expect(two.endsWith("Z")).toBe(true);
  });
});
```

- [ ] **Step 2: Run and confirm they fail** → neither file finds its module.

- [ ] **Step 3: Implement**

`ui/src/model/halo.ts`:

```ts
import type { Halo, HostAction } from "./keymap";

export type Slot = { label: string; action: HostAction | null };
export const SLOT_COUNT = 8;
const empty = (): Slot => ({ label: "", action: null });

export function slotsFrom(halo: Halo | null): Slot[] {
  const slots = Array.from({ length: SLOT_COUNT }, empty);
  halo?.options.slice(0, SLOT_COUNT).forEach((o, i) => { slots[i] = { label: o.label, action: JSON.parse(JSON.stringify(o.action)) }; });
  return slots;
}

export function haloFrom(id: string, name: string, slots: Slot[]): Halo {
  return { id, name: name.trim(), options: slots.filter((s) => s.action).map((s) => ({ label: s.label.trim(), action: s.action! })) };
}

export function haloProblems(name: string, slots: Slot[]): string[] {
  const problems: string[] = [];
  const n = name.trim();
  if (!n) problems.push("Name must not be empty");
  else if ([...n].length > 80) problems.push("Name must be 80 characters or fewer");
  if (!slots.some((s) => s.action)) problems.push("At least one option is required");
  slots.forEach((s, i) => {
    if (!s.action) return;
    if (!s.label.trim()) problems.push(`Slot ${i + 1} has an action but no name`);
    else if ([...s.label.trim()].length > 80) problems.push(`The name of slot ${i + 1} must be 80 characters or fewer`);
  });
  return problems;
}

export function moveSlot(slots: Slot[], from: number, delta: -1 | 1): Slot[] {
  const to = from + delta;
  if (to < 0 || to >= slots.length) return slots;
  const out = slots.map((s) => ({ ...s }));
  [out[from], out[to]] = [out[to]!, out[from]!];
  return out;
}

export function clearSlot(slots: Slot[], i: number): Slot[] {
  const out = slots.map((s) => ({ ...s }));
  out[i] = empty();
  return out;
}
```

`ui/src/lib/wedge.ts`:

```ts
// Segmented ring geometry: N equal wedges, wedge 0 centered on 12 o'clock, clockwise. In SVG coordinates y points down.
const polar = (r: number, angle: number, cx: number, cy: number) => ({ x: cx + r * Math.sin(angle), y: cy - r * Math.cos(angle) });
const fmt = (v: number) => (Math.abs(v) < 1e-9 ? 0 : Math.round(v * 1000) / 1000);

export function wedgeCenter(n: number, i: number, r: number, cx = 0, cy = 0) {
  const a = (i * 2 * Math.PI) / Math.max(n, 1);
  const p = polar(r, a, cx, cy);
  return { x: fmt(p.x), y: fmt(p.y) };
}

export function wedgePath(n: number, i: number, outer: number, inner: number, cx = 0, cy = 0): string {
  if (n <= 1) {
    // Full ring: two half circles joined together (outer clockwise, inner counterclockwise).
    const o1 = polar(outer, 0, cx, cy), o2 = polar(outer, Math.PI, cx, cy);
    const i1 = polar(inner, 0, cx, cy), i2 = polar(inner, Math.PI, cx, cy);
    return `M ${fmt(o1.x)} ${fmt(o1.y)} A ${outer} ${outer} 0 1 1 ${fmt(o2.x)} ${fmt(o2.y)} A ${outer} ${outer} 0 1 1 ${fmt(o1.x)} ${fmt(o1.y)} ` +
      `M ${fmt(i1.x)} ${fmt(i1.y)} A ${inner} ${inner} 0 1 0 ${fmt(i2.x)} ${fmt(i2.y)} A ${inner} ${inner} 0 1 0 ${fmt(i1.x)} ${fmt(i1.y)} Z`;
  }
  const step = (2 * Math.PI) / n;
  const start = i * step - step / 2, end = start + step;
  const large = step > Math.PI ? 1 : 0;
  const o1 = polar(outer, start, cx, cy), o2 = polar(outer, end, cx, cy);
  const i1 = polar(inner, end, cx, cy), i2 = polar(inner, start, cx, cy);
  return `M ${fmt(o1.x)} ${fmt(o1.y)} A ${outer} ${outer} 0 ${large} 1 ${fmt(o2.x)} ${fmt(o2.y)} L ${fmt(i1.x)} ${fmt(i1.y)} A ${inner} ${inner} 0 ${large} 0 ${fmt(i2.x)} ${fmt(i2.y)} Z`;
}
```

- [ ] **Step 4: Run the tests** → all green.
- [ ] **Step 5: Commit** `git add ui && git commit -m "feat(ui): halo slot model and wedge geometry"`.

---

### Task 3: "Action mode" of the keycode palette and halo category entries

**Files:**
- Modify: `ui/src/components/Palette.svelte`, `ui/src/pages/Keymap.svelte`, `ui/src/lib/i18n.ts`
- Test: `ui/src/pages/__tests__/palette.test.svelte.ts` (append)

**Interfaces:**
- New `Palette` props (all optional; the default keeps the existing gesture mode):
  - `mode?: "gesture" | "action"` (in `action` mode it does not read `draft.selection`, and every choice yields a `HostAction` through the `onAction` callback; the output mode segments and ▽ / ⊠ are not shown; the Layer category is hidden)
  - `onAction?: (a: HostAction) => void`
  - `excludeHalo?: string | null` (hides this id in the halo category — the one being edited)
  - `onEditHalo?: (id: string | null) => void` (the "Edit" button on a halo card and the "New halo" card; `null` = new)
  - `crumb?: string` (breadcrumb text in `action` mode, such as "Slot 3")
- New `Keymap.svelte` prop: `onEditHalo: (id: string | null) => void`, passed through to Palette.
- In `action` mode, APP / macro cards produce **inline** actions (`application` / `macro`, copied from the `actionLibrary` item), because halo options cannot reference the action library.

- [ ] **Step 1: Write the failing tests (append to `palette.test.svelte.ts`)**

```ts
import Palette from "../../components/Palette.svelte";
import type { HostAction } from "../../model/keymap";
// … import list

describe("Palette action mode", () => {
  it("emits actions instead of writing the draft, hides Layer and the halo being edited", () => {
    setLang("zh");
    const draft = $state<{ v: Draft }>({ v: loadSaved(initialDraft(), load()) });
    const got: HostAction[] = [];
    app = mount(Palette, { target: document.body, props: { get draft() { return draft.v; }, set draft(d: Draft) { draft.v = d; }, halos: draft.v.map!.halos!, apps: [], macros: [], mode: "action", onAction: (a: HostAction) => got.push(a), excludeHalo: "main", crumb: "Slot 1" } });
    flushSync();
    expect(byText("Layer")).toBeUndefined();
    expect(byText("保持按住")).toBeUndefined();
    expect(document.body.textContent).toContain("Slot 1");
    byText("Enter")!.click();
    flushSync();
    expect(got).toEqual([{ keyboard: { _0: [{ type: 2, code: 0x28 }] } }]);
    expect(draft.v.dirty).toBe(false);
    byText("光环")!.click();
    flushSync();
    expect(document.body.textContent).not.toContain("Main menu");
    expect(document.body.textContent).toContain("More");
    byText("指针")!.click();
    flushSync();
    byText("↑")!.click();
    flushSync();
    expect(got[1]).toEqual({ pointerMove: { _0: { dx: 0, dy: -20 } } });
  });
  it("offers new / edit halo entries in gesture mode", () => {
    setLang("zh");
    const draft = $state<{ v: Draft }>({ v: loadSaved(initialDraft(), load()) });
    const edits: (string | null)[] = [];
    app = mount(Keymap, { target: document.body, props: { get draft() { return draft.v; }, set draft(d: Draft) { draft.v = d; }, snapshot: null, onEditHalo: (id: string | null) => edits.push(id) } });
    flushSync();
    byText("光环")!.click();
    flushSync();
    byText("新建光环")!.click();
    flushSync();
    expect(edits).toEqual([null]);
    ([...document.querySelectorAll("button[data-edit-halo]")][0] as HTMLButtonElement).click();
    flushSync();
    expect(edits).toEqual([null, "main"]);
  });
});
```

- [ ] **Step 2: Run and confirm they fail** → two cases fail.

- [ ] **Step 3: Implement**

`<script>` of `Palette.svelte`:

```ts
  let { draft = $bindable(), halos, apps, macros, mode = "gesture", onAction, excludeHalo = null, onEditHalo, crumb }: {
    draft: Draft; halos: Halo[]; apps: NamedHostAction[]; macros: NamedHostAction[];
    mode?: "gesture" | "action"; onAction?: (a: HostAction) => void; excludeHalo?: string | null; onEditHalo?: (id: string | null) => void; crumb?: string;
  } = $props();
  const actionMode = $derived(mode === "action");
  /** Gesture mode writes the draft; action mode only calls back. */
  const emitEntries = (entries: KeyEntry[]) => { if (actionMode) onAction?.({ keyboard: { _0: entries } }); else draft = assignEntries(draft, entries); };
  const emitAction = (a: HostAction) => { if (actionMode) onAction?.(a); else draft = assignAction(draft, a); };
  const visibleHalos = $derived(halos.filter((h) => h.id !== excludeHalo));
  const layerAllowed = $derived(!actionMode && !rotation && sel.gesture !== "double");
```

Template changes:
- Category buttons: `{#if c.id === "layer" && actionMode}{:else}<button …>{/if}` (action mode does not render Layer).
- Breadcrumb: `{actionMode ? crumb ?? "" : `${t(CONTROL_NAMES[sel.index] ?? "")} › ${t(gestureName[sel.gesture] ?? "")}`}`; the output mode segments are rendered only when `!actionMode`.
- `KeyGrid`: `showTransparent={!actionMode && sel.layer !== 0}`, `onPick={(e) => emitEntries(e)}`, `onClear` in action mode is `onAction?.({ keyboard: { _0: [{ type: 2, code: 0 }] } })`, `onTransparent` does not change.
- Pointer: `pointer()` becomes `emitAction({ pointerMove: … })`.
- Halo category:

```svelte
      <div class="cards">
        {#each visibleHalos as h, i}
          <div class="item halo">
            <button class="pick" onclick={() => emitAction({ halo: { _0: h.id } })}><small>◎ H{i}</small>{h.name}</button>
            {#if onEditHalo}<button class="edit" data-edit-halo={h.id} title={t("编辑光环")} onclick={() => onEditHalo?.(h.id)}>✎</button>{/if}
          </div>
        {/each}
        {#if onEditHalo}<button class="item new" onclick={() => onEditHalo?.(null)}>＋ {t("新建光环")}</button>{/if}
      </div>
```

- APP / macro category: `emitAction(item.action)` in action mode (inline copy), still `assignAction(draft, { library: { _0: item.id } })` in gesture mode:

```svelte
        {#each (category === "app" ? apps : macros) as item}<button class="item" onclick={() => (actionMode ? emitAction(item.action) : (draft = assignAction(draft, { library: { _0: item.id } })))}>…</button>{/each}
```

Add styles: `.item.halo { display: flex; align-items: stretch; width: 150px; } .item.halo .pick { flex: 1; display: flex; flex-direction: column; align-items: center; gap: 2px; border-radius: 8px 0 0 8px; } .item.halo .edit { width: 32px; border-radius: 0 8px 8px 0; background: var(--card-on); } .item.new { border: 1px dashed var(--muted); background: transparent; color: var(--muted); }`.

`Keymap.svelte`: props gain `onEditHalo?: (id: string | null) => void`, `<Palette … {onEditHalo} />`.

Add to `i18n.ts`: `"编辑光环": "Edit halo"`, `"新建光环": "New halo"`.

- [ ] **Step 4: Run** `npm test && npm run check`, all green (the existing gesture mode tests do not change).
- [ ] **Step 5: Commit** `git add ui && git commit -m "feat(ui): palette action mode and halo new/edit entries"`.

---

### Task 4: Replace the wheel overlay window with the segmented ring

**Files:**
- Create: `ui/src/components/HaloWheel.svelte`
- Modify: `ui/src/halo.ts`, `ui/src/lib/tauri.ts` (the `haloShow` event carries `size`; the mock pushes fake events)
- Delete: `ui/src/components/HaloBubbles.svelte`
- Test: `ui/src/components/__tests__/wheel.test.svelte.ts`

**Interfaces:**
- `haloShow` of `UiEvent` becomes `{ kind: "haloShow"; halo: Halo; selected: number; size: number }` (`size` = outer diameter in pixels, which Rust sets to 280 / 360 / 440 according to the settings; implemented in Task 5, and in this task the frontend tolerates its absence: `size ?? 360`).
- `HaloWheel` props: `{ halo: Halo | null; selected: number; size: number }`; root element `.wheel`, each wedge is `path.wedge[data-index]`, highlighted with `class="sel"`; the center `.center` shows the name of the highlighted item; `.hint` is the hint. Rust sets the window to `size × (size + 28)` (one line for the hint at the bottom).

- [ ] **Step 1: Write the failing test**

```ts
import { describe, it, expect, afterEach } from "vitest";
import { mount, unmount, flushSync } from "svelte";
import HaloWheel from "../HaloWheel.svelte";
import { setLang } from "../../lib/i18n";

let app: ReturnType<typeof mount> | undefined;
afterEach(() => { if (app) unmount(app); app = undefined; document.body.innerHTML = ""; });
const kb = (c: number) => ({ keyboard: { _0: [{ type: 2, code: c }] } });

describe("halo wheel", () => {
  it("draws one wedge per option, highlights the selection and names it in the centre", () => {
    setLang("zh");
    const halo = { id: "m", name: "Main menu", options: [{ label: "One", action: kb(4) }, { label: "Two", action: kb(5) }, { label: "Three", action: kb(6) }] };
    app = mount(HaloWheel, { target: document.body, props: { halo, selected: 1, size: 360 } });
    flushSync();
    expect(document.querySelectorAll("path.wedge")).toHaveLength(3);
    expect(document.querySelector("path.wedge.sel")!.getAttribute("data-index")).toBe("1");
    expect(document.querySelector(".center")!.textContent).toContain("Two");
    expect(document.body.textContent).toContain("拧旋钮选择");
    const svg = document.querySelector("svg")!;
    expect(svg.getAttribute("width")).toBe("360");
  });
  it("renders nothing without a halo", () => {
    app = mount(HaloWheel, { target: document.body, props: { halo: null, selected: 0, size: 280 } });
    flushSync();
    expect(document.querySelectorAll("path.wedge")).toHaveLength(0);
  });
});
```

- [ ] **Step 2: Run and confirm it fails** → module not found.

- [ ] **Step 3: Implement `HaloWheel.svelte`**

```svelte
<script lang="ts">
  import { t } from "../lib/i18n";
  import { wedgePath, wedgeCenter } from "../lib/wedge";
  import type { Halo } from "../model/keymap";
  let { halo, selected, size }: { halo: Halo | null; selected: number; size: number } = $props();
  const outer = $derived(size / 2 - 4);
  const inner = $derived(outer * 0.6);
  const c = $derived(size / 2);
  const n = $derived(halo?.options.length ?? 0);
  const labelR = $derived((outer + inner) / 2);
  const fontSize = $derived(n > 6 ? 12 : 13);
</script>

{#if halo}
  <div class="wheel" style:width={`${size}px`}>
    <svg width={size} height={size} viewBox={`0 0 ${size} ${size}`}>
      {#each halo.options as o, i}
        <path class="wedge" class:sel={i === selected} data-index={i} d={wedgePath(n, i, outer, inner, c, c)} />
      {/each}
      {#each halo.options as o, i}
        {@const p = wedgeCenter(n, i, labelR, c, c)}
        <text class="label" class:sel={i === selected} x={p.x} y={p.y} font-size={fontSize} text-anchor="middle" dominant-baseline="middle">{o.label}</text>
      {/each}
    </svg>
    <div class="center" style:top={`${c}px`} style:width={`${inner * 1.7}px`} style:height={`${inner * 1.7}px`}>{halo.options[selected]?.label ?? halo.name}</div>
    <div class="hint">{t("拧旋钮选择 · 按下确认 · 按任意键取消")}</div>
  </div>
{/if}

<style>
  :global(html, body) { margin: 0; background: transparent; overflow: hidden; }
  .wheel { position: relative; font: 13px/1.3 system-ui, sans-serif; color: #e6e9f0; }
  .wedge { fill: rgba(27, 31, 42, .9); stroke: rgba(230, 233, 240, .18); stroke-width: 1.5; transition: fill 90ms; }
  .wedge.sel { fill: #f2c9b5; }
  .label { fill: #e6e9f0; pointer-events: none; }
  .label.sel { fill: #0b1220; font-weight: 700; }
  .center { position: absolute; left: 50%; transform: translate(-50%, -50%); border-radius: 50%; background: rgba(17, 20, 28, .94); border: 2px solid rgba(242, 201, 181, .6); display: flex; align-items: center; justify-content: center; text-align: center; font-weight: 600; padding: 8px; box-sizing: border-box; }
  .hint { text-align: center; color: rgba(230, 233, 240, .6); font-size: 11px; height: 28px; line-height: 28px; }
</style>
```

(The `top` of `.center` uses `style:top={c}px` relative to the SVG, because `.wheel` also contains the 28 px hint line.)

`ui/src/halo.ts`:

```ts
import { mount } from "svelte";
import HaloWheel from "./components/HaloWheel.svelte";
import { subscribe, type UiEvent } from "./lib/tauri";
import type { Halo } from "./model/keymap";

const state = $state({ halo: null as Halo | null, selected: 0, size: 360 });
mount(HaloWheel, { target: document.body, props: state });
subscribe((e: UiEvent) => {
  if (e.kind === "haloShow") { state.halo = e.halo; state.selected = e.selected; state.size = e.size ?? 360; }
  else if (e.kind === "haloSelect") state.selected = e.selected;
  else if (e.kind === "haloHide") state.halo = null;
});
```

`$state` cannot be used in a `.ts` file: rename `halo.ts` to `halo.svelte.ts` (Svelte 5 allows runes in `.svelte.ts`), with `src="/src/halo.svelte.ts"` in `halo.html`; `csp.test.ts` is unaffected. `tauri.ts`: add `size?: number` to the `haloShow` type; in the mock `subscribe`, push a `haloShow` every 6 seconds (using `example.halos[0]`, `size: 360`) and a `haloHide` 3 seconds later, so that `halo.html` can be viewed in a browser.

Delete `HaloBubbles.svelte`.

- [ ] **Step 4: Run** `npm test && npm run check && npm run build`; open `http://localhost:5177/halo.html` in a browser to see the segmented ring (the mock shows it every 6 seconds).
- [ ] **Step 5: Commit** `git add -A ui && git commit -m "feat(ui): Surface-Dial style halo wheel"`.

---

### Task 5: Rust — wheel settings (position / timeout / size) and `set_settings`

**Files:**
- Modify: `apps/halokey/src/main.rs`, `crates/runtime/src/lib.rs`
- Test: `mod tests` of `apps/halokey/src/main.rs` (`settings_merge_keeps_unknown_and_defaults`)

**Interfaces:**
- `AppSettings { idle_minutes: u64, halo: HaloSettings }`, `HaloSettings { position: "pointer"|"center", timeout_seconds: u64, size: "small"|"medium"|"large" }`, all `#[serde(default)]`, camelCase; `HaloSettings::size_px() -> u32` (280 / 360 / 440).
- Command `set_settings(patch: serde_json::Value) -> Result<AppSettings, String>`: read the existing settings → JSON deep merge (overwriting only the keys that appear in the patch) → validate (`timeoutSeconds` 1–60, `idleMinutes` ≤ 1440) → write the file → send `idleMinutes` and `halo.timeoutSeconds` to the runtime → return the merged settings. `set_idle_minutes` stays (internally it now calls `set_settings`).
- Runtime: `Config.halo_timeout: Duration`, `Command::SetHaloTimeout(Duration)`, and `Worker.halo_timeout` replaces the constant `HALO_TIMEOUT` (the constant is kept as the default).
- `UiEvent::HaloShow { halo, selected, size: u32 }`; when showing, the window gets `set_size(size, size + 28)` and is positioned according to `position`.

- [ ] **Step 1: Write the failing test (append to `mod tests` of `main.rs`)**

```rust
    #[test]
    fn settings_merge_keeps_unknown_and_defaults() {
        let old: serde_json::Value = serde_json::json!({ "idleMinutes": 10, "future": true });
        let patch = serde_json::json!({ "halo": { "size": "large" } });
        let merged = merge_settings(old, &patch).unwrap();
        assert_eq!(merged.idle_minutes, 10);
        assert_eq!(merged.halo.size, HaloSize::Large);
        assert_eq!(merged.halo.timeout_seconds, 4, "a missing section uses defaults");
        assert_eq!(merged.halo.position, HaloPosition::Pointer);
        let json = serde_json::to_value(&merged).unwrap();
        assert_eq!(json["halo"]["size"], "large");
        assert_eq!(json["halo"]["timeoutSeconds"], 4);
        assert!(merge_settings(serde_json::json!({}), &serde_json::json!({ "halo": { "timeoutSeconds": 0 } })).is_err());
        assert_eq!(HaloSettings::default().size_px(), 360);
    }
```

Run: `cargo test -p halokey-app 2>&1 | grep -E "^error|cannot find"` → compile errors.

- [ ] **Step 2: Implement the settings types and the merge**

```rust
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
        HaloSettings { position: HaloPosition::Pointer, timeout_seconds: 4, size: HaloSize::Medium }
    }
}
impl HaloSettings {
    fn size_px(&self) -> u32 {
        match self.size {
            HaloSize::Small => 280,
            HaloSize::Medium => 360,
            HaloSize::Large => 440,
        }
    }
}
#[derive(Serialize, serde::Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase", default)]
struct AppSettings {
    idle_minutes: u64,
    halo: HaloSettings,
}
impl Default for AppSettings {
    fn default() -> Self {
        AppSettings { idle_minutes: 5, halo: HaloSettings::default() }
    }
}

/// Deep merge: keys that appear in the patch overwrite, everything else is kept (including keys this version does not know).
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

fn merge_settings(mut current: serde_json::Value, patch: &serde_json::Value) -> Result<AppSettings, String> {
    if !current.is_object() {
        current = serde_json::json!({});
    }
    deep_merge(&mut current, patch);
    let settings: AppSettings = serde_json::from_value(current).map_err(|e| format!("Invalid settings format: {e}"))?;
    if !(1..=60).contains(&settings.halo.timeout_seconds) {
        return Err("The wheel auto-close time must be 1–60 seconds".into());
    }
    if settings.idle_minutes > 1440 {
        return Err("The idle time must be at most 1440 minutes".into());
    }
    Ok(settings)
}
```

Change `load_settings` to read the raw `Value` first (keeping unknown keys): add `fn load_settings_value(config_path) -> serde_json::Value` (unreadable → `{}`), and `load_settings` = `merge_settings(load_settings_value(..), &json!({})).unwrap_or_default()`. `save_settings` writes the merged `AppSettings` (unknown keys would be lost — acceptable, since the test only requires them to be kept in the merge stage; serializing `settings` before `save_settings` and then `deep_merge`-ing it into the raw Value achieves both: `let mut raw = load_settings_value(..); deep_merge(&mut raw, &serde_json::to_value(settings)?); write(raw)`, so write it this way).

Command:

```rust
#[tauri::command]
fn set_settings(state: State<'_, App>, patch: serde_json::Value) -> Result<AppSettings, String> {
    let settings = merge_settings(load_settings_value(&state.config_path), &patch)?;
    save_settings(&state.config_path, &settings)?;
    let guard = state.service.lock().map_err(|e| e.to_string())?;
    let service = guard.as_ref().ok_or("The service is not running")?;
    let idle = (settings.idle_minutes > 0).then(|| std::time::Duration::from_secs(settings.idle_minutes * 60));
    if !service.send(Command::SetIdleTimeout(idle))
        || !service.send(Command::SetHaloTimeout(std::time::Duration::from_secs(settings.halo.timeout_seconds)))
    {
        return Err("The device thread has exited".into());
    }
    Ok(settings)
}
```

`set_idle_minutes` becomes `set_settings(state, json!({ "idleMinutes": minutes })).map(|_| ())`. Register `set_settings` in `generate_handler!`. At startup, `Config { halo_timeout: Duration::from_secs(settings.halo.timeout_seconds), .. }`.

- [ ] **Step 3: Make the runtime timeout configurable**

`crates/runtime/src/lib.rs`: add `pub halo_timeout: Duration` to `Config` (add `halo_timeout: HALO_TIMEOUT` where the CLI constructs `Config { … }`; find them all with `grep -rn "Config {" crates apps`); add `SetHaloTimeout(Duration)` to `Command`; add `halo_timeout: Duration` to `Worker` (taken from config in `new()`); add `Ok(Command::SetHaloTimeout(t)) => self.halo_timeout = t,` to both command loops (the waiting loop and the connection loop, in the same places as `SetIdleTimeout`); change the timeout check `h.last_input.elapsed() > HALO_TIMEOUT` to `> self.halo_timeout`.

- [ ] **Step 4: Adjust the window according to the settings when showing**

The `Event::HaloShow` branch of `forward()`:

```rust
        Event::HaloShow(halo, selected) => {
            let settings = load_settings(&app.state::<App>().config_path);
            let size = settings.halo.size_px();
            if let Some(w) = app.get_webview_window("halo") {
                let _ = w.set_size(tauri::PhysicalSize::new(size, size + 28));
                let placed = settings.halo.position == HaloPosition::Pointer
                    && match app.cursor_position() {
                        Ok(pos) => w
                            .set_position(tauri::PhysicalPosition::new(
                                (pos.x - f64::from(size) / 2.0).max(0.0),
                                (pos.y - f64::from(size) / 2.0).max(0.0),
                            ))
                            .is_ok(),
                        Err(_) => false,
                    };
                if !placed {
                    let _ = w.center();
                }
                let _ = w.show();
            }
            UiEvent::HaloShow { halo, selected, size }
        }
```

Add the field `size: u32` to `UiEvent::HaloShow`. Change `width/height` of the halo window in `tauri.conf.json` to 360 / 388 (default medium size).

- [ ] **Step 5: Verify** `cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace`; restart after `cargo build --release -p halokey-app`: pressing the knob (with knob press = halo in the config) should bring up a 360 px segmented ring.
- [ ] **Step 6: Commit** `git add -A && git commit -m "feat(app,runtime): halo wheel settings (position, timeout, size) via set_settings"`.

---

### Task 6: Halo editor page + routing

**Files:**
- Create: `ui/src/pages/HaloEditor.svelte`, `ui/src/components/RingPreview.svelte`
- Modify: `ui/src/App.svelte`, `ui/src/pages/Keymap.svelte` (pass `onEditHalo` through, already done in Task 3), `ui/src/lib/i18n.ts`
- Test: `ui/src/pages/__tests__/halo-editor.test.svelte.ts`

**Interfaces:**
- `App` page state: `page: "keymap" | "settings" | "halo"`, `editing: { id: string | null }`; on entering the editor, remember `returnTo = draft.selection`.
- `HaloEditor` props: `{ draft: Draft (bindable); haloId: string | null; onClose: (savedId: string | null) => void }`. Save: `haloProblems` is empty → `upsertHalo` → `onClose(id)`; cancel → `onClose(null)`; delete (only when editing an existing one) → `deleteHalo`, and if there are references show "Referenced by …, cannot delete".
- When `App` receives `onClose(savedId)`: if it was **new** and `savedId` is non-empty, `assignAction(draft, { halo: { _0: savedId } })` to the gesture of `returnTo` (`select` back to it first); then `page = "keymap"`.
- `RingPreview` props: `{ slots: Slot[]; selected: number; onPick: (i: number) => void }`: 8 wedges (`path.wedge[data-index]`); slots with an action show the name + short action name, empty slots show ＋; the selected one gets `sel`.

- [ ] **Step 1: Write the failing tests**

```ts
import { describe, it, expect, afterEach } from "vitest";
import { mount, unmount, flushSync } from "svelte";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import HaloEditor from "../HaloEditor.svelte";
import { initialDraft, loadSaved, type Draft } from "../../model/draft";
import type { HostKeymap } from "../../model/keymap";
import { setLang } from "../../lib/i18n";

const load = (): HostKeymap => JSON.parse(readFileSync(resolve(__dirname, "../../../../docs/examples/halo-menu.json"), "utf8"));
let app: ReturnType<typeof mount> | undefined;
afterEach(() => { if (app) unmount(app); app = undefined; document.body.innerHTML = ""; });
const buttons = () => [...document.querySelectorAll("button")] as HTMLButtonElement[];
const byText = (t: string) => buttons().find((b) => b.textContent?.trim() === t);
const setInput = (el: HTMLInputElement, v: string) => { el.value = v; el.dispatchEvent(new Event("input", { bubbles: true })); };

describe("halo editor", () => {
  it("creates a halo from the palette and reports problems before saving", () => {
    setLang("zh");
    const draft = $state<{ v: Draft }>({ v: loadSaved(initialDraft(), load()) });
    const closed: (string | null)[] = [];
    app = mount(HaloEditor, { target: document.body, props: { get draft() { return draft.v; }, set draft(d: Draft) { draft.v = d; }, haloId: null, onClose: (id: string | null) => closed.push(id) } });
    flushSync();
    expect(document.querySelectorAll("path.wedge")).toHaveLength(8);
    byText("保存光环")!.click();
    flushSync();
    expect(document.body.textContent).toContain("Name must not be empty");
    expect(document.body.textContent).toContain("At least one option is required");
    expect(closed).toEqual([]);
    setInput(document.querySelector("input[data-role=halo-name]") as HTMLInputElement, "Tools");
    (document.querySelectorAll("path.wedge")[2] as SVGElement).dispatchEvent(new MouseEvent("click", { bubbles: true }));
    flushSync();
    expect(document.body.textContent).toContain("槽位 3");
    byText("Enter")!.click();
    flushSync();
    setInput(document.querySelectorAll("input[data-role=slot-label]")[2] as HTMLInputElement, "Enter");
    byText("保存光环")!.click();
    flushSync();
    expect(closed).toEqual(["halo-1"]);
    const h = draft.v.map!.halos!.find((x) => x.id === "halo-1")!;
    expect(h.name).toBe("Tools");
    expect(h.options).toEqual([{ label: "Enter", action: { keyboard: { _0: [{ type: 2, code: 0x28 }] } } }]);
  });
  it("edits an existing halo, moves slots, and refuses to delete a referenced one", () => {
    setLang("zh");
    const draft = $state<{ v: Draft }>({ v: loadSaved(initialDraft(), load()) });
    const closed: (string | null)[] = [];
    app = mount(HaloEditor, { target: document.body, props: { get draft() { return draft.v; }, set draft(d: Draft) { draft.v = d; }, haloId: "main", onClose: (id: string | null) => closed.push(id) } });
    flushSync();
    expect((document.querySelector("input[data-role=halo-name]") as HTMLInputElement).value).toBe("Main menu");
    ([...document.querySelectorAll("button[data-role=slot-down]")][0] as HTMLButtonElement).click();
    flushSync();
    byText("保存光环")!.click();
    flushSync();
    expect(draft.v.map!.halos![0]!.options[1]!.label).toBe("Text editor");
    expect(closed).toEqual(["main"]);
  });
  it("blocks deleting a referenced halo", () => {
    setLang("zh");
    const draft = $state<{ v: Draft }>({ v: loadSaved(initialDraft(), load()) });
    app = mount(HaloEditor, { target: document.body, props: { get draft() { return draft.v; }, set draft(d: Draft) { draft.v = d; }, haloId: "more", onClose: () => {} } });
    flushSync();
    byText("删除光环")!.click();
    flushSync();
    expect(document.body.textContent).toContain("光环「Main menu」槽位 7");
    expect(draft.v.map!.halos).toHaveLength(2);
  });
});
```

- [ ] **Step 2: Run and confirm they fail** → module not found.

- [ ] **Step 3: `RingPreview.svelte`**

```svelte
<script lang="ts">
  import { wedgePath, wedgeCenter } from "../lib/wedge";
  import { actionLabel } from "../model/labels";
  import type { Slot } from "../model/halo";
  import type { Halo } from "../model/keymap";
  let { slots, selected, onPick, halos = [] }: { slots: Slot[]; selected: number; onPick: (i: number) => void; halos?: Halo[] } = $props();
  const SIZE = 400, C = 200, OUTER = 190, INNER = 110;
</script>

<svg class="ring" width={SIZE} height={SIZE} viewBox={`0 0 ${SIZE} ${SIZE}`}>
  {#each slots as s, i}
    <path class="wedge" class:sel={i === selected} class:filled={!!s.action} data-index={i} d={wedgePath(slots.length, i, OUTER, INNER, C, C)} role="button" tabindex="0" onclick={() => onPick(i)} onkeydown={(e) => e.key === "Enter" && onPick(i)} />
  {/each}
  {#each slots as s, i}
    {@const p = wedgeCenter(slots.length, i, (OUTER + INNER) / 2, C, C)}
    <text class="name" x={p.x} y={p.y - 7} text-anchor="middle" font-size="12">{s.action ? s.label || "（未命名）" : "＋"}</text>
    {#if s.action}<text class="act" x={p.x} y={p.y + 9} text-anchor="middle" font-size="10">{actionLabel(s.action, null, halos)}</text>{/if}
  {/each}
  <circle cx={C} cy={C} r="58" class="hub" />
  <text x={C} y={C + 4} text-anchor="middle" font-size="13" class="hubtext">{selected + 1} / 8</text>
</svg>

<style>
  .wedge { fill: var(--card); stroke: var(--bg); stroke-width: 2; cursor: pointer; }
  .wedge.filled { fill: var(--card-on); }
  .wedge.sel { fill: var(--accent); }
  .name { fill: var(--text); pointer-events: none; }
  .act { fill: var(--muted); pointer-events: none; }
  .hub { fill: var(--bg); stroke: var(--line); stroke-width: 2; }
  .hubtext { fill: var(--muted); }
</style>
```

- [ ] **Step 4: `HaloEditor.svelte`**

```svelte
<script lang="ts">
  import { t } from "../lib/i18n";
  import RingPreview from "../components/RingPreview.svelte";
  import Palette from "../components/Palette.svelte";
  import { actionLabel } from "../model/labels";
  import { slotsFrom, haloFrom, haloProblems, moveSlot, clearSlot, type Slot } from "../model/halo";
  import { newHaloId, upsertHalo, deleteHalo, haloActionAllowed, type Draft } from "../model/draft";
  import type { HostAction } from "../model/keymap";

  let { draft = $bindable(), haloId, onClose }: { draft: Draft; haloId: string | null; onClose: (savedId: string | null) => void } = $props();
  const existing = $derived(haloId ? (draft.map?.halos ?? []).find((h) => h.id === haloId) ?? null : null);
  const id = haloId ?? newHaloId(draft.map!);
  let name = $state(existing?.name ?? "");
  let slots = $state<Slot[]>(slotsFrom(existing));
  let selected = $state(0);
  let problems = $state<string[]>([]);
  let blocked = $state<string[]>([]);
  const halos = $derived(draft.map?.halos ?? []);

  function pickAction(a: HostAction) {
    if (!haloActionAllowed(a, id)) { problems = [t("光环选项不能引用功能库、切层或自己")]; return; }
    const s = slots.map((x) => ({ ...x }));
    s[selected] = { label: s[selected]!.label, action: a };
    slots = s; problems = [];
  }
  function save() {
    problems = haloProblems(name, slots);
    if (problems.length) return;
    draft = upsertHalo(draft, haloFrom(id, name, slots));
    onClose(id);
  }
  function remove() {
    const r = deleteHalo(draft, id);
    if (r.blockedBy.length) { blocked = r.blockedBy; return; }
    draft = r.draft; onClose(null);
  }
</script>

<div class="page">
  <header>
    <button class="back" onclick={() => onClose(null)} title={t("返回")}>←</button>
    <h2>{existing ? t("编辑光环") : t("新建光环")}</h2>
    <input data-role="halo-name" placeholder={t("光环名称")} bind:value={name} />
    <span class="id mono">{id}</span>
  </header>
  <section class="body">
    <RingPreview {slots} {selected} {halos} onPick={(i) => (selected = i)} />
    <div class="slots">
      {#each slots as s, i}
        <div class="slot" class:on={i === selected} role="button" tabindex="0" onclick={() => (selected = i)} onkeydown={(e) => e.key === "Enter" && (selected = i)}>
          <span class="n mono">{i + 1}</span>
          <input data-role="slot-label" placeholder={t("名称")} value={s.label} oninput={(e) => { const v = (e.target as HTMLInputElement).value; const c = slots.map((x) => ({ ...x })); c[i] = { ...c[i]!, label: v }; slots = c; }} />
          <span class="act">{s.action ? actionLabel(s.action, null, halos) : t("（空）")}</span>
          <span class="ops">
            <button data-role="slot-up" disabled={i === 0} onclick={(e) => { e.stopPropagation(); slots = moveSlot(slots, i, -1); selected = Math.max(0, i - 1); }}>↑</button>
            <button data-role="slot-down" disabled={i === slots.length - 1} onclick={(e) => { e.stopPropagation(); slots = moveSlot(slots, i, 1); selected = Math.min(slots.length - 1, i + 1); }}>↓</button>
            <button data-role="slot-clear" disabled={!s.action && !s.label} onclick={(e) => { e.stopPropagation(); slots = clearSlot(slots, i); }}>✕</button>
          </span>
        </div>
      {/each}
    </div>
  </section>
  <Palette bind:draft {halos} apps={(draft.map?.actionLibrary ?? []).filter((a) => "application" in a.action)} macros={(draft.map?.actionLibrary ?? []).filter((a) => "macro" in a.action)} mode="action" onAction={pickAction} excludeHalo={id} crumb={`${t("槽位")} ${selected + 1}`} />
  <footer>
    {#if problems.length}<span class="bad">{problems.join("; ")}</span>{/if}
    {#if blocked.length}<span class="bad">{t("被以下位置引用，无法删除")}: {blocked.join(", ")}</span>{/if}
    {#if existing}<button onclick={remove}>{t("删除光环")}</button>{/if}
    <button onclick={() => onClose(null)}>{t("取消")}</button>
    <button class="primary" onclick={save}>{t("保存光环")}</button>
  </footer>
</div>

<style>
  .page { display: flex; flex-direction: column; min-height: 100%; }
  header { display: flex; align-items: center; gap: 14px; padding: 12px 22px; border-bottom: 1px solid var(--line); }
  header h2 { margin: 0; font-size: 16px; }
  header input { flex: 0 0 260px; }
  .back { background: none; font-size: 18px; padding: 2px 8px; }
  .id { color: var(--muted); font-size: 12px; }
  .mono { font-family: var(--mono); }
  .body { display: grid; grid-template-columns: 420px 1fr; gap: 24px; padding: 16px 22px; align-items: center; }
  .slots { display: flex; flex-direction: column; gap: 6px; }
  .slot { display: grid; grid-template-columns: 24px 1fr 1.2fr auto; gap: 10px; align-items: center; background: var(--card); border-radius: 10px; padding: 6px 12px; border: 1px solid transparent; cursor: pointer; }
  .slot.on { border-color: var(--accent); }
  .slot .n { color: var(--muted); }
  .slot .act { color: var(--accent); font-size: 13px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .slot .ops { display: flex; gap: 4px; } .slot .ops button { padding: 2px 8px; }
  footer { display: flex; justify-content: flex-end; align-items: center; gap: 10px; padding: 12px 22px; border-top: 1px solid var(--line); position: sticky; bottom: 0; background: var(--bg); }
  .bad { color: var(--bad); margin-right: auto; font-size: 13px; }
</style>
```

Add to `i18n.ts`: `"光环名称": "Halo name"`, `"返回": "Back"`, `"名称": "Name"`, `"（空）": "(empty)"`, `"槽位": "Slot"`, `"删除光环": "Delete halo"`, `"取消": "Cancel"`, `"保存光环": "Save halo"`, `"被以下位置引用，无法删除": "Cannot delete, referenced by"`, `"光环选项不能引用功能库、切层或自己": "A halo option cannot use the library, a layer switch or this halo itself"`, `"（未命名）": "(unnamed)"`. `"（未命名）"` / `"＋"` in `RingPreview` must go through `t()` (the i18n scan test would block them).

- [ ] **Step 5: `App.svelte` routing**

```ts
  let page = $state<"keymap" | "settings" | "halo">("keymap");
  let editing = $state<{ id: string | null; wasNew: boolean; returnTo: Selection } | null>(null);
  function openHalo(id: string | null) {
    editing = { id, wasNew: id === null, returnTo: draft.selection };
    page = "halo";
  }
  function closeHalo(savedId: string | null) {
    if (editing?.wasNew && savedId) {
      draft = assignAction(select(draft, editing.returnTo), { halo: { _0: savedId } });
    }
    editing = null;
    page = "keymap";
  }
```

Template: `{:else if page === "halo"}<HaloEditor bind:draft haloId={editing?.id ?? null} onClose={closeHalo} />{/if}`; `<Keymap … onEditHalo={openHalo} />`; in the editor, `TopBar` gets `"keymap"` as its `page` (the Keymap tab stays highlighted). `import { assignAction, select, type Selection } from "./model/draft"`.

- [ ] **Step 6: Run** `npm test && npm run check && npm run build`; in the browser: keymap page → Halo → New halo → the editor works.
- [ ] **Step 7: Commit** `git add -A ui && git commit -m "feat(ui): full-page halo editor with ring preview and slot list"`.

---

### Task 7: "Halo wheel" card on the settings page + documentation + hardware checklist

**Files:**
- Modify: `ui/src/pages/Settings.svelte`, `ui/src/lib/tauri.ts` (`AppSettings.halo`, `api.setSettings`), `ui/src/lib/i18n.ts`, `docs/03-config-format.md` (+zh), `docs/01-architecture.md` (+zh)
- Test: `ui/src/pages/__tests__/settings.test.svelte.ts` (append)

**Interfaces:**
- `AppSettings = { idleMinutes: number; halo: { position: "pointer" | "center"; timeoutSeconds: number; size: "small" | "medium" | "large" } }`; `api.setSettings(patch: Partial<…deep>): Promise<AppSettings>` (mock: deep merge into memory).
- New "Halo wheel" card on the settings page: position segments [Around the pointer][Screen center], auto-close dropdown 2 / 4 / 6 / 10 seconds, size segments [Small][Medium][Large]; every change calls `setSettings` immediately, and failures show red text in the row.
- Change the phase 1 hint "Phase 1: settings are read-only" to "Writable items will be completed in later plans".

- [ ] **Step 1: Write the failing test (append to `settings.test.svelte.ts`)**

```ts
import { api } from "../../lib/tauri";
  it("writes halo settings through the bridge", async () => {
    setLang("zh");
    app = mount(Settings, { target: document.body, props: { snapshot } });
    await tick(); await tick();
    flushSync();
    expect(document.body.textContent).toContain("光环转盘");
    ([...document.querySelectorAll("button")].find((b) => b.textContent?.trim() === "大") as HTMLButtonElement).click();
    await tick(); await tick();
    expect((await api.getSettings()).halo.size).toBe("large");
    const sel = document.querySelector("select[data-role=halo-timeout]") as HTMLSelectElement;
    sel.value = "10"; sel.dispatchEvent(new Event("change", { bubbles: true }));
    await tick(); await tick();
    expect((await api.getSettings()).halo.timeoutSeconds).toBe(10);
  });
```

- [ ] **Step 2: Run and confirm it fails**.

- [ ] **Step 3: Implement**

`tauri.ts`:

```ts
export type HaloSettings = { position: "pointer" | "center"; timeoutSeconds: number; size: "small" | "medium" | "large" };
export type AppSettings = { idleMinutes: number; halo: HaloSettings };
let mockSettings: AppSettings = { idleMinutes: 5, halo: { position: "pointer", timeoutSeconds: 4, size: "medium" } };
// in api:
  getSettings: (): Promise<AppSettings> => isTauri() ? invoke("get_settings") : Promise.resolve(JSON.parse(JSON.stringify(mockSettings))),
  setSettings: (patch: { idleMinutes?: number; halo?: Partial<HaloSettings> }): Promise<AppSettings> => isTauri() ? invoke("set_settings", { patch }) : Promise.resolve((mockSettings = { ...mockSettings, ...patch, halo: { ...mockSettings.halo, ...(patch.halo ?? {}) } }, JSON.parse(JSON.stringify(mockSettings)))),
```

`Settings.svelte`: `let halo = $state<HaloSettings>({ position: "pointer", timeoutSeconds: 4, size: "medium" })`, with `halo = (await api.getSettings()).halo` in `load()`; the new card goes next to "Power" (in the `.two` grid):

```svelte
    <section class="card">
      <h3>{t("光环转盘")}</h3>
      <div class="row"><span class="k">{t("出现位置")}</span><span class="v seg">
        <button class:on={halo.position === "pointer"} onclick={() => setHalo({ position: "pointer" })}>{t("指针周围")}</button>
        <button class:on={halo.position === "center"} onclick={() => setHalo({ position: "center" })}>{t("屏幕中央")}</button></span></div>
      <div class="row"><span class="k">{t("自动关闭")}</span><span class="v"><select data-role="halo-timeout" value={String(halo.timeoutSeconds)} onchange={(e) => setHalo({ timeoutSeconds: Number((e.target as HTMLSelectElement).value) })}>{#each [2, 4, 6, 10] as s}<option value={String(s)}>{s} {t("秒")}</option>{/each}</select></span></div>
      <div class="row"><span class="k">{t("大小")}</span><span class="v seg">
        {#each [["small", "小"], ["medium", "中"], ["large", "大"]] as [v, name]}<button class:on={halo.size === v} onclick={() => setHalo({ size: v as HaloSettings["size"] })}>{t(name)}</button>{/each}</span></div>
      {#if haloError}<p class="bad">{haloError}</p>{/if}
    </section>
```

```ts
  let haloError = $state("");
  async function setHalo(patch: Partial<HaloSettings>) {
    try { halo = (await api.setSettings({ halo: patch })).halo; haloError = ""; } catch (e) { haloError = String(e); }
  }
```

The segments reuse the `.seg` and `.on` styles (see `OutputModeSegment`). Add to `i18n`: `"光环转盘"` (already there), `"出现位置": "Position"`, `"指针周围": "Around the pointer"`, `"屏幕中央": "Screen centre"`, `"自动关闭": "Auto close"`, `"秒": "s"`, `"大小": "Size"`, `"小": "Small"`, `"中": "Medium"`, `"大": "Large"`, and change the text of `"第 1 期：设置页只读；写入项在后续计划中"` and its English to `"其余写入项在后续计划中补全"` / `"Remaining settings become editable in later phases"` (delete the old key).

Documentation: append to the end of §4 Halo in `docs/03-config-format.md` the sentence "The settings window's halo editor writes only slots that have an action, in slot order; the on-screen wheel's position, timeout and size live in `settings.json` (`halo` section), not in the keymap." (with the counterpart in the Chinese version). Append to milestone 4 in `docs/01-architecture.md` "**Wheel redesign + halo editor 2026-10-18** (phase 3): Surface-Dial style wedge wheel with size / position / timeout settings; full-page halo editor." (with the counterpart in the Chinese version).

- [ ] **Step 4: Full check** `python3 tools/check_docs.py && cd ui && npm test && npm run check && npm run build && cd .. && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace && cargo build --release -p halokey-app`.

- [ ] **Step 5: Hardware checklist (this machine, record each item in the commit message)**

1. With a halo assigned to the knob press, press the knob: the segmented ring appears around the pointer, medium size 360 px, with the first wedge highlighted and its name in the center; turning the knob moves the highlight clockwise; pressing executes and closes; any key cancels; it closes automatically after 4 seconds without input.
2. On the settings page, change the size to "Large", the position to "Screen center" and the timeout to 10 seconds: press the knob again, and the ring is 440 px, centered, and closes after 10 seconds; change them back.
3. Keymap page → Halo → New halo: name "Tools", slot 1 Enter, slot 3 pointer →20, slot 5 another halo "More"; after saving, the current gesture is automatically assigned the halo "Tools"; save locally; press that gesture → the wheel appears with 3 wedges (1 = full ring? No, 3), choose the 3rd and press → the "More" wheel opens (nested).
4. Edit "Main menu": move slot 1 down, rename it, save; the wheel order changes accordingly.
5. Delete "More": a message says it is referenced by "Main menu, slot 7"; clear slot 7 of the main menu, save, then delete again → success; Rust reports no error after saving locally.
6. A halo with only 1 option: the wheel is a full ring, turning does not crash, pressing executes.
7. English interface: the editor, wheel hint and settings card are all in English.
8. After restarting the app, the `halo` section of `settings.json` is still there, and `idleMinutes` is not lost.

- [ ] **Step 6: Commit and push**

```bash
git add -A && git commit -m "feat(ui,docs): halo wheel settings card; phase 3 complete

Co-Authored-By: Claude Fable 5.1 <noreply@anthropic.com>" && git push origin main
```

---

## Self-check record

- Spec coverage: §4.4 cards + new / edit entries of the halo category (Task 3); §5.1 editor: full page, 8-slot ring preview, slot list (name / short action name / move up and down / delete), reused keycode palette without Layer, an action can be another halo, bottom bar cancel / save, empty slots not written to the config (Tasks 2, 6); §5.2 segmented ring sizes 280 / 360 / 440, inner diameter 60%, clockwise from 12 o'clock, accent color highlight, center name, hint line, configurable position / timeout (Tasks 4, 5); §6 halo wheel card (Task 7); §7 `halo` section of `settings.json` (Task 5); §8 `set_settings(partial)` (Task 5; merging in `get_autostart / set_autostart` is left for phase 5). The Wayland degradation is a known limitation and is not touched in this phase.
- Type consistency: `Slot` / `slotsFrom` / `haloFrom` / `haloProblems` / `moveSlot` / `clearSlot` (Task 2) have the same names in Task 6; `wedgePath(n, i, outer, inner, cx, cy)` / `wedgeCenter(n, i, r, cx, cy)` have the same parameters in Tasks 4, 6; `upsertHalo` / `deleteHalo` / `haloReferences` / `haloActionAllowed` / `newHaloId` (Task 1) have the same names in Task 6; `mode / onAction / excludeHalo / onEditHalo / crumb` of `Palette` (Task 3) have the same names in Task 6; `AppSettings.halo` and the fields of Rust `HaloSettings` match in camelCase (Tasks 5, 7); `haloShow.size` is consistent in Tasks 4, 5.
- The five Review Focus items: 1 → Task 1 `deleteHalo` test + Task 6 "blocks deleting"; 2 → Task 1 `haloActionAllowed` + Task 3 `excludeHalo` tests; 3 → Task 2 `haloProblems` + Task 6 test of the message before saving; 4 → Task 2 `wedgePath` n=1, 2 tests + hardware checklist item 6; 5 → Task 5 Rust merge test.
- Parts without automated tests: `SetHaloTimeout` in the runtime (Worker needs a fake backend) and the Tauri window size / position — covered by items 1 and 2 of the hardware checklist; record per the Ruling during execution.
