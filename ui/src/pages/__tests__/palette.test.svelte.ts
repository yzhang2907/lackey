import { describe, it, expect, afterEach } from "vitest";
import { mount, unmount, flushSync } from "svelte";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import Keymap from "../Keymap.svelte";
import Palette from "../../components/Palette.svelte";
import type { HostAction } from "../../model/keymap";
import { initialDraft, loadSaved, controlAt, select, type Draft } from "../../model/draft";
import type { HostKeymap } from "../../model/keymap";
import { setLang } from "../../lib/i18n";

const load = (): HostKeymap =>
  JSON.parse(readFileSync(resolve(__dirname, "../../../../docs/examples/halo-menu.json"), "utf8"));
let app: ReturnType<typeof mount> | undefined;
afterEach(() => {
  if (app) unmount(app);
  app = undefined;
  document.body.innerHTML = "";
});
const buttons = () => [...document.querySelectorAll("button")] as HTMLButtonElement[];
const byLabel = (label: string) =>
  document.querySelector<HTMLButtonElement>(`button[aria-label="${label}"]`);
const byText = (text: string) => buttons().find((b) => b.textContent?.trim() === text);

describe("Keymap palette", () => {
  it("assigns a keycap to the selected gesture and marks the draft dirty", () => {
    setLang("en");
    const draft = $state<{ v: Draft }>({ v: loadSaved(initialDraft(), load()) });
    app = mount(Keymap, {
      target: document.body,
      props: {
        get draft() {
          return draft.v;
        },
        set draft(d: Draft) {
          draft.v = d;
        },
      },
    });
    flushSync();
    expect(document.body.textContent).toContain("Top key › Press");
    byText("Enter")!.click();
    flushSync();
    expect(draft.v.dirty).toBe(true);
    expect(controlAt(draft.v.map!, 0, 0)!.press).toEqual([{ type: 2, code: 0x28 }]);
    expect(byText("Hold")).toBeTruthy();
  });
  it("hides hold for rotation, disables Layer for rotation, and assigns pointer moves", () => {
    setLang("en");
    const draft = $state<{ v: Draft }>({ v: loadSaved(initialDraft(), load()) });
    app = mount(Keymap, {
      target: document.body,
      props: {
        get draft() {
          return draft.v;
        },
        set draft(d: Draft) {
          draft.v = d;
        },
      },
    });
    flushSync();
    buttons()
      .find((b) => b.textContent?.includes("Turn right"))!
      .click();
    flushSync();
    expect(byText("Hold")).toBeUndefined();
    expect(byText("Tap once")!.classList.contains("on")).toBe(true);
    expect(byText("Layer")!.disabled).toBe(true);
    byText("Mouse")!.click();
    flushSync();
    byLabel("Move pointer →")!.click();
    flushSync();
    expect(controlAt(draft.v.map!, 0, 4)!.pressAction).toEqual({
      pointerMove: { _0: { dx: 20, dy: 0 } },
    });
  });
  it("offers toggle hold for keys, including double press, and hides it for rotation", () => {
    setLang("en");
    const draft = $state<{ v: Draft }>({
      v: select(loadSaved(initialDraft(), load()), { layer: 0, index: 0, gesture: "double" }),
    });
    app = mount(Keymap, {
      target: document.body,
      props: {
        get draft() {
          return draft.v;
        },
        set draft(d: Draft) {
          draft.v = d;
        },
      },
    });
    flushSync();
    expect(byText("Toggle hold")).toBeUndefined(); // nothing to hold yet
    byText("Enter")!.click();
    flushSync();
    expect(byText("Hold")).toBeUndefined();
    byText("Toggle hold")!.click();
    flushSync();
    expect(controlAt(draft.v.map!, 0, 0)!.doublePressBehavior).toBe("toggle");
    expect(byText("Toggle hold")!.classList.contains("on")).toBe(true);
    buttons()
      .find((b) => b.textContent?.includes("Turn right"))!
      .click();
    flushSync();
    expect(byText("Toggle hold")).toBeUndefined();
    expect(byText("Tap once")!.classList.contains("on")).toBe(true);
  });
  it("keeps the Layer panel on double press without the held layers and assigns the others", () => {
    setLang("en");
    const draft = $state<{ v: Draft }>({
      v: select(loadSaved(initialDraft(), load()), { layer: 0, index: 0, gesture: "double" }),
    });
    app = mount(Keymap, {
      target: document.body,
      props: {
        get draft() {
          return draft.v;
        },
        set draft(d: Draft) {
          draft.v = d;
        },
      },
    });
    flushSync();
    byText("Layer")!.click();
    flushSync();
    expect(byLabel("Layer 1 while held")!.disabled).toBe(true);
    expect(byLabel("Switch to layer 0")).toBeTruthy();
    expect(byLabel("Layer 0 on or off")).toBeNull();
    expect(byLabel("Layer 0 for next press")).toBeNull();
    byLabel("Layer 2 on or off")!.click();
    flushSync();
    expect(controlAt(draft.v.map!, 0, 0)!.doublePressAction).toEqual({ toggleLayer: { _0: 2 } });
    expect(byText("Tap once")).toBeUndefined(); // a layer switch cannot be held or repeated
    byLabel("Layer 3 for next press")!.click();
    flushSync();
    expect(controlAt(draft.v.map!, 0, 0)!.doublePressAction).toEqual({ oneShotLayer: { _0: 3 } });
  });
  it("assigns a scroll with the chosen notches from the Mouse panel", () => {
    setLang("en");
    const draft = $state<{ v: Draft }>({
      v: select(loadSaved(initialDraft(), load()), { layer: 0, index: 4, gesture: "press" }),
    });
    app = mount(Keymap, {
      target: document.body,
      props: {
        get draft() {
          return draft.v;
        },
        set draft(d: Draft) {
          draft.v = d;
        },
      },
    });
    flushSync();
    byText("Mouse")!.click();
    flushSync();
    const input = document.querySelector<HTMLInputElement>("input[data-role=scroll-notches]")!;
    input.value = "5";
    input.dispatchEvent(new Event("input"));
    flushSync();
    byLabel("Scroll ↓")!.click();
    flushSync();
    expect(controlAt(draft.v.map!, 0, 4)!.pressAction).toEqual({
      scroll: { _0: { dx: 0, dy: 5 } },
    });
    // Input outside 1–10 is clamped, so no value that Rust would reject is written.
    input.value = "40";
    input.dispatchEvent(new Event("input"));
    flushSync();
    byLabel("Scroll ←")!.click();
    flushSync();
    expect(controlAt(draft.v.map!, 0, 4)!.pressAction).toEqual({
      scroll: { _0: { dx: -10, dy: 0 } },
    });
  });
  it("leaves the Layer panel when a rotation gets selected", () => {
    setLang("en");
    const draft = $state<{ v: Draft }>({ v: loadSaved(initialDraft(), load()) });
    app = mount(Keymap, {
      target: document.body,
      props: {
        get draft() {
          return draft.v;
        },
        set draft(d: Draft) {
          draft.v = d;
        },
      },
    });
    flushSync();
    byText("Layer")!.click();
    flushSync();
    expect(byLabel("Layer 1 while held")).toBeTruthy();
    buttons()
      .find((b) => b.textContent?.includes("Turn right"))!
      .click();
    flushSync();
    expect(byLabel("Layer 1 while held")).toBeNull();
    expect(byText("Enter")).toBeTruthy();
  });
});

describe("Palette action mode", () => {
  it("emits actions instead of writing the draft, hides Layer and the halo being edited", () => {
    setLang("en");
    const draft = $state<{ v: Draft }>({ v: loadSaved(initialDraft(), load()) });
    const got: HostAction[] = [];
    app = mount(Palette, {
      target: document.body,
      props: {
        get draft() {
          return draft.v;
        },
        set draft(d: Draft) {
          draft.v = d;
        },
        halos: draft.v.map!.halos!,
        apps: [],
        macros: [],
        mode: "action",
        onAction: (a: HostAction) => got.push(a),
        excludeHalo: "main",
        crumb: "Slot 1",
      },
    });
    flushSync();
    expect(byText("Layer")).toBeUndefined();
    expect(byText("Hold")).toBeUndefined();
    expect(byText("Clear")).toBeUndefined(); // action mode has no "Clear"; clearing goes through the slot's ✕
    expect(document.body.textContent).toContain("Slot 1");
    byText("Enter")!.click();
    flushSync();
    expect(got).toEqual([{ keyboard: { _0: [{ type: 2, code: 0x28 }] } }]);
    expect(draft.v.dirty).toBe(false);
    byText("Halo")!.click();
    flushSync();
    expect(document.body.textContent).not.toContain(load().halos![0]!.name);
    expect(document.body.textContent).toContain(load().halos![1]!.name);
    byText("Mouse")!.click();
    flushSync();
    byLabel("Move pointer ↑")!.click();
    flushSync();
    expect(got[1]).toEqual({ pointerMove: { _0: { dx: 0, dy: -20 } } });
  });
  it("offers new / edit halo entries in gesture mode", () => {
    setLang("en");
    const draft = $state<{ v: Draft }>({ v: loadSaved(initialDraft(), load()) });
    const edits: (string | null)[] = [];
    app = mount(Keymap, {
      target: document.body,
      props: {
        get draft() {
          return draft.v;
        },
        set draft(d: Draft) {
          draft.v = d;
        },
        onEditHalo: (id: string | null) => edits.push(id),
      },
    });
    flushSync();
    byText("Halo")!.click();
    flushSync();
    byText("New halo")!.click();
    flushSync();
    expect(edits).toEqual([null]);
    ([...document.querySelectorAll("button[data-edit-halo]")][0] as HTMLButtonElement).click();
    flushSync();
    expect(edits).toEqual([null, "main"]);
  });
  it("clears or inherits the selected gesture from the crumb-row quick buttons", () => {
    setLang("en");
    const draft = $state<{ v: Draft }>({ v: loadSaved(initialDraft(), load()) });
    app = mount(Keymap, {
      target: document.body,
      props: {
        get draft() {
          return draft.v;
        },
        set draft(d: Draft) {
          draft.v = d;
        },
      },
    });
    flushSync();
    expect(byText("Same as layer 0")).toBeUndefined(); // the base layer has no layer below it
    byText("Clear")!.click();
    flushSync();
    expect(controlAt(draft.v.map!, 0, 0)!.press).toEqual([{ type: 2, code: 0 }]);
    (
      [...document.querySelectorAll(".seg button")].find(
        (b) => b.textContent?.trim() === "1",
      ) as HTMLButtonElement
    ).click();
    flushSync();
    byText("Same as layer 0")!.click();
    flushSync();
    expect(controlAt(draft.v.map!, 1, 0)!.inheritedGestures).toContain("press");
    expect(byText("Hold")).toBeUndefined(); // set on layer 0
    expect(document.querySelectorAll(".grid .special")).toHaveLength(0); // the keycap grid has only keys
  });
});
