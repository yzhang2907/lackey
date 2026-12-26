import { describe, it, expect } from "vitest";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import {
  initialDraft,
  loadSaved,
  select,
  assignEntries,
  assignAction,
  clearGesture,
  setTransparent,
  setBehavior,
  setTapCount,
  revert,
  markSaved,
  controlAt,
  resolvedControl,
  effectiveLighting,
  hasOwnLighting,
  setLightEffect,
  setFollowBase,
  setLighting,
  unsavedParts,
  newHaloId,
  upsertHalo,
  deleteHalo,
  haloReferences,
  haloActionAllowed,
  newUuid,
  nextSlot,
  upsertLibraryItem,
  deleteLibraryItem,
  libraryReferences,
  libraryItems,
} from "../draft";
import type { HostAction, NamedHostAction } from "../keymap";
import type { HostKeymap } from "../keymap";
import { setLang } from "../../lib/i18n";

const load = (): HostKeymap =>
  JSON.parse(readFileSync(resolve(__dirname, "../../../../docs/examples/halo-menu.json"), "utf8"));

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
    expect(controlAt(d.map!, 0, 1)!.pressAction).toEqual({
      pointerMove: { _0: { dx: 20, dy: 0 } },
    });
    d = revert(d);
    expect(d.dirty).toBe(false);
    expect(controlAt(d.map!, 0, 1)!.press).toEqual(load().controls[1]!.press);
  });
  it("is not dirty after choosing what is already set", () => {
    const saved = load();
    let d = loadSaved(initialDraft(), saved);
    for (const c of saved.controls) {
      d = select(d, { layer: 0, index: c.index, gesture: "press" });
      d = setBehavior(d, c.index >= 4 ? "tap" : (c.pressBehavior ?? "hold"));
      d = setTapCount(d, c.pressTapCount ?? 2);
      d = c.pressAction ? assignAction(d, c.pressAction) : assignEntries(d, c.press);
      expect(d.dirty).toBe(false);
    }
    d = setTransparent(select(d, { layer: 3, index: 0, gesture: "press" }));
    expect(d.dirty).toBe(false);
  });
  it("is no longer dirty once a change is undone by hand", () => {
    let d = select(loadSaved(initialDraft(), load()), { layer: 0, index: 0, gesture: "press" });
    const before = controlAt(d.map!, 0, 0)!.pressBehavior ?? "hold";
    d = setBehavior(d, "burst");
    expect(d.dirty).toBe(true);
    d = setBehavior(d, before);
    expect(d.dirty).toBe(false);
    d = assignEntries(select(d, { layer: 3, index: 0, gesture: "press" }), [{ type: 2, code: 4 }]);
    expect(d.dirty).toBe(true);
    d = setTransparent(d);
    expect(d.dirty).toBe(false);
  });
  it("keeps lights set to off apart from lights left alone", () => {
    const saved = load();
    delete saved.lighting;
    const d = setLightEffect(loadSaved(initialDraft(), saved), 1, { mode: "off" });
    expect(d.dirty).toBe(true);
  });
  it("does not overwrite a dirty draft when a new saved map arrives", () => {
    let d = loadSaved(initialDraft(), load());
    d = assignEntries(select(d, { layer: 0, index: 0, gesture: "press" }), [
      { type: 2, code: 0x04 },
    ]);
    const incoming = load();
    incoming.doublePressWindow = 0.3;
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
    expect(resolvedControl(d.map!, 2, 1).press).toEqual(load().controls[1]!.press);
    d = setTransparent(select(d, { layer: 2, index: 1, gesture: "long" }));
    expect(controlAt(d.map!, 2, 1)!.inheritedGestures).toEqual([
      "press",
      "doublePress",
      "longPress",
    ]);
    expect(controlAt(d.map!, 2, 1)!.longPress).toBeUndefined();
  });
  it("clears gestures, rejects rotation extras and clamps tap counts", () => {
    let d = loadSaved(initialDraft(), load());
    d = clearGesture(select(d, { layer: 0, index: 0, gesture: "press" }));
    expect(controlAt(d.map!, 0, 0)!.press).toEqual([{ type: 2, code: 0 }]);
    d = clearGesture(select(d, { layer: 0, index: 0, gesture: "double" }));
    expect(controlAt(d.map!, 0, 0)!.doublePress).toBeUndefined();
    const before = JSON.stringify(d.map);
    d = assignEntries(select(d, { layer: 0, index: 4, gesture: "long" }), [
      { type: 2, code: 0x04 },
    ]);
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
  it("allows toggle hold on every key gesture but never on rotation", () => {
    let d = loadSaved(initialDraft(), load());
    for (const gesture of ["press", "double", "long"] as const)
      d = setBehavior(select(d, { layer: 0, index: 3, gesture }), "toggle");
    expect(controlAt(d.map!, 0, 3)).toMatchObject({
      pressBehavior: "toggle",
      doublePressBehavior: "toggle",
      longPressBehavior: "toggle",
    });
    const before = JSON.stringify(d.map);
    // After the selection moves from a key to a rotation, toggle hold neither carries over nor can be set.
    for (const layer of [0, 1])
      for (const index of [4, 5])
        for (const gesture of ["press", "double", "long"] as const)
          d = setBehavior(select(d, { layer, index, gesture }), "toggle");
    expect(JSON.stringify(d.map)).toBe(before);
  });
  it("refuses momentary layer on rotation and double press", () => {
    let d = loadSaved(initialDraft(), load());
    const before = JSON.stringify(d.map);
    d = assignAction(select(d, { layer: 0, index: 4, gesture: "press" }), {
      momentaryLayer: { _0: 1 },
    });
    d = assignAction(select(d, { layer: 0, index: 0, gesture: "double" }), {
      momentaryLayer: { _0: 1 },
    });
    expect(JSON.stringify(d.map)).toBe(before);
    expect(d.dirty).toBe(false);
    d = assignAction(select(d, { layer: 0, index: 0, gesture: "long" }), {
      momentaryLayer: { _0: 2 },
    });
    expect(controlAt(d.map!, 0, 0)!.longPressAction).toEqual({ momentaryLayer: { _0: 2 } });
  });
  it("allows TG / TO / OSL on any key gesture but refuses them on rotation", () => {
    let d = loadSaved(initialDraft(), load());
    const before = JSON.stringify(d.map);
    for (const a of [
      { toggleLayer: { _0: 1 } },
      { toLayer: { _0: 0 } },
      { oneShotLayer: { _0: 3 } },
    ] as HostAction[]) {
      d = assignAction(select(d, { layer: 0, index: 5, gesture: "press" }), a);
    }
    expect(JSON.stringify(d.map)).toBe(before);
    d = assignAction(select(d, { layer: 0, index: 0, gesture: "double" }), {
      toggleLayer: { _0: 1 },
    });
    expect(controlAt(d.map!, 0, 0)!.doublePressAction).toEqual({ toggleLayer: { _0: 1 } });
    d = assignAction(select(d, { layer: 1, index: 3, gesture: "press" }), { toLayer: { _0: 0 } });
    expect(controlAt(d.map!, 1, 3)!.pressAction).toEqual({ toLayer: { _0: 0 } });
    d = assignAction(select(d, { layer: 0, index: 2, gesture: "long" }), {
      oneShotLayer: { _0: 2 },
    });
    expect(controlAt(d.map!, 0, 2)!.longPressAction).toEqual({ oneShotLayer: { _0: 2 } });
  });
});

describe("draft lighting", () => {
  const loadLit = (): HostKeymap =>
    JSON.parse(
      readFileSync(resolve(__dirname, "../../../../docs/examples/layer-backlight.json"), "utf8"),
    );
  it("resolves effective lighting per layer", () => {
    const m = loadLit();
    expect(effectiveLighting(m, 0)!.lights[0]!.mode).toBe("solid");
    expect(effectiveLighting(m, 1)!.lights[0]!.mode).toBe("breathe");
    expect(effectiveLighting(m, 2)!.lights[0]!.mode).toBe("solid");
    expect(hasOwnLighting(m, 2)).toBe(false);
    expect(effectiveLighting(load(), 0)).toBeNull();
  });
  it("edits create a record for the selected layer and mark dirty", () => {
    let d = loadSaved(initialDraft(), loadLit());
    d = setLightEffect(select(d, { layer: 2, index: 0, gesture: "press" }), 3, {
      mode: "breathe",
      brightness: 7,
    });
    expect(d.dirty).toBe(true);
    const l2 = d.map!.layers!.find((l) => l.id === 2)!;
    expect(l2.lighting!.lights[3]).toEqual({ mode: "breathe", brightness: 7 });
    expect(l2.lighting!.lights[0]).toEqual({ mode: "solid", brightness: 10 }); // the other lights are copied from the effective backlight
    expect(l2.controls).toEqual([]);
  });
  it("follow toggles create and delete the record cleanly", () => {
    let d = loadSaved(initialDraft(), loadLit());
    d = select(d, { layer: 1, index: 0, gesture: "press" });
    d = setFollowBase(d, true);
    expect(d.map!.layers!.find((l) => l.id === 1)!.lighting).toBeUndefined();
    d = setFollowBase(d, false);
    expect(d.map!.layers!.find((l) => l.id === 1)!.lighting!.lights[0]).toEqual({
      mode: "solid",
      brightness: 10,
    });
    const before = JSON.stringify(d.map);
    d = setFollowBase(select(d, { layer: 0, index: 0, gesture: "press" }), true);
    expect(JSON.stringify(d.map)).toBe(before);
  });
  it("edits start from all-off when nothing exists", () => {
    let d = loadSaved(initialDraft(), load());
    expect(d.map!.lighting).toBeUndefined();
    d = setLightEffect(d, 0, { brightness: 12 });
    expect(d.map!.lighting!.lights[0]).toEqual({ mode: "off", brightness: 12 });
    expect(d.map!.lighting!.lights[1]).toEqual({ mode: "off", brightness: 0 });
  });
  it("sets all lights of the selected layer at once", () => {
    let d = loadSaved(initialDraft(), loadLit());
    const lighting = {
      lights: Array.from({ length: 4 }, () => ({ mode: "solid" as const, brightness: 4 })),
    };
    d = setLighting(select(d, { layer: 2, index: 0, gesture: "press" }), lighting);
    expect(effectiveLighting(d.map!, 2)).toEqual(lighting);
    expect(effectiveLighting(d.map!, 0)).not.toEqual(lighting);
  });
  it("tells unsaved lights and unsaved keys apart", () => {
    const saved = loadSaved(initialDraft(), loadLit());
    expect(unsavedParts(saved)).toEqual({ keymap: false, lights: false });
    const lights = setLightEffect(saved, 3, { mode: "breathe" });
    expect(unsavedParts(lights)).toEqual({ keymap: false, lights: true });
    const keys = assignEntries(saved, [{ type: 2, code: 0x29 }]);
    expect(unsavedParts(keys)).toEqual({ keymap: true, lights: false });
    expect(unsavedParts(assignEntries(lights, [{ type: 2, code: 0x29 }]))).toEqual({
      keymap: true,
      lights: true,
    });
  });
  it("clamps brightness to 0–20", () => {
    let d = loadSaved(initialDraft(), loadLit());
    d = setLightEffect(d, 0, { brightness: 99 });
    expect(d.map!.lighting!.lights[0]!.brightness).toBe(20);
    d = setLightEffect(d, 0, { brightness: -4 });
    expect(d.map!.lighting!.lights[0]!.brightness).toBe(0);
  });
});

describe("draft halos", () => {
  const loadHalo = (): HostKeymap =>
    JSON.parse(
      readFileSync(resolve(__dirname, "../../../../docs/examples/halo-menu.json"), "utf8"),
    );
  it("allocates ids and upserts", () => {
    let d = loadSaved(initialDraft(), loadHalo());
    expect(newHaloId(d.map!)).toBe("halo-1");
    d = upsertHalo(d, {
      id: "halo-1",
      name: "New",
      options: [{ label: "A", action: { keyboard: { _0: [{ type: 2, code: 4 }] } } }],
    });
    expect(d.dirty).toBe(true);
    expect(d.map!.halos!.map((h) => h.id)).toEqual(["main", "more", "halo-1"]);
    expect(newHaloId(d.map!)).toBe("halo-2");
    d = upsertHalo(d, { id: "main", name: "Renamed", options: d.map!.halos![0]!.options });
    expect(d.map!.halos![0]!.name).toBe("Renamed");
    expect(d.map!.halos).toHaveLength(3);
  });
  it("lists references and refuses to delete a referenced halo", () => {
    const m = loadHalo();
    expect(haloReferences(m, "main")).toEqual([
      "Knob press › Press",
      `Halo “${m.halos![1]!.name}” slot 2`,
    ]); // in the example, the second halo has an option back to the first
    expect(haloReferences(m, "more")).toEqual([`Halo “${m.halos![0]!.name}” slot 7`]);
    let d = loadSaved(initialDraft(), m);
    const r = deleteHalo(d, "more");
    expect(r.blockedBy).toEqual([`Halo “${m.halos![0]!.name}” slot 7`]);
    expect(r.draft.map!.halos).toHaveLength(2);
    expect(r.draft.dirty).toBe(false);
    d = upsertHalo(d, {
      id: "halo-1",
      name: "Orphan",
      options: [{ label: "x", action: { keyboard: { _0: [{ type: 2, code: 4 }] } } }],
    });
    const r2 = deleteHalo(d, "halo-1");
    expect(r2.blockedBy).toEqual([]);
    expect(r2.draft.map!.halos!.map((h) => h.id)).toEqual(["main", "more"]);
  });
  it("names references in the current language", () => {
    const m = loadHalo();
    m.halos![0]!.name = "Main";
    m.halos![1]!.name = "More";
    try {
      setLang("zh");
      expect(haloReferences(m, "main")).toEqual(["旋钮按下 › 单击", "光环「More」的选项 2"]);
      setLang("ja");
      expect(haloReferences(m, "main")).toEqual(["ノブ押し込み › 押す", "ハロー「More」の項目 2"]);
    } finally {
      setLang("en");
    }
  });
  it("finds references inside layers", () => {
    let d = loadSaved(initialDraft(), loadHalo());
    d = assignAction(select(d, { layer: 2, index: 1, gesture: "long" }), { halo: { _0: "more" } });
    expect(haloReferences(d.map!, "more")).toEqual([
      `Halo “${d.map!.halos![0]!.name}” slot 7`,
      "Layer 2 › Middle key › Long press",
    ]);
  });
  it("blocks self-reference, library and layer actions in halo options", () => {
    expect(haloActionAllowed({ halo: { _0: "x" } }, "x")).toBe(false);
    expect(haloActionAllowed({ halo: { _0: "y" } }, "x")).toBe(true);
    expect(haloActionAllowed({ library: { _0: "a" } }, null)).toBe(false);
    expect(haloActionAllowed({ momentaryLayer: { _0: 1 } }, null)).toBe(false);
    expect(haloActionAllowed({ toggleLayer: { _0: 1 } }, null)).toBe(false);
    expect(haloActionAllowed({ toLayer: { _0: 0 } }, null)).toBe(false);
    expect(haloActionAllowed({ oneShotLayer: { _0: 1 } }, null)).toBe(false);
    expect(haloActionAllowed({ pointerMove: { _0: { dx: 1, dy: 0 } } }, null)).toBe(true);
    expect(haloActionAllowed({ scroll: { _0: { dx: 0, dy: 3 } } }, null)).toBe(true);
  });
});

describe("draft action library", () => {
  const loadApps = (): HostKeymap =>
    JSON.parse(
      readFileSync(
        resolve(__dirname, "../../../../docs/examples/switch-apps-and-macro.json"),
        "utf8",
      ),
    );
  const app = (id: string, slot: number, name = "X"): NamedHostAction => ({
    id,
    name,
    slot,
    action: { application: { _0: { bundleIdentifier: "x", path: "", name } } },
  });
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
    for (let s = 0; s < 16; s++)
      d = upsertLibraryItem(d, app(`33333333-3333-4333-8333-${String(s).padStart(12, "0")}`, s));
    expect(nextSlot(d.map!, "application")).toBeNull();
  });
  it("lists references and blocks deleting a referenced item", () => {
    let d = loadSaved(initialDraft(), load());
    const id = "44444444-4444-4444-8444-444444444444";
    d = upsertLibraryItem(d, app(id, 0, "Chrome"));
    d = assignAction(select(d, { layer: 0, index: 0, gesture: "long" }), { library: { _0: id } });
    d = assignAction(select(d, { layer: 1, index: 2, gesture: "press" }), { library: { _0: id } });
    expect(libraryReferences(d.map!, id)).toEqual([
      "Top key › Long press",
      "Layer 1 › Bottom key › Press",
    ]);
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
