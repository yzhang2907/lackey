import type {
  Behavior,
  ControlActionMap,
  Gesture,
  Halo,
  HostAction,
  HostKeymap,
  KeyEntry,
  LayerLighting,
  LightEffect,
  NamedHostAction,
} from "./keymap";
import { CONTROL_NAMES } from "./labels";
import { clone } from "../lib/clone";
import { t, type Key } from "../lib/i18n";
import { isLayerAction, isRotation } from "./keymap";
import { sameKeymap, sameKeys, sameLights } from "./same";

export type Selection = { layer: number; index: number; gesture: Gesture };
export type Draft = {
  saved: HostKeymap | null;
  map: HostKeymap | null;
  selection: Selection;
  /** The draft differs from `saved`; see `withMap`. */
  dirty: boolean;
};

const GKEY = { press: "press", double: "doublePress", long: "longPress" } as const;
const AKEY = {
  press: "pressAction",
  double: "doublePressAction",
  long: "longPressAction",
} as const;
const BKEY = {
  press: "pressBehavior",
  double: "doublePressBehavior",
  long: "longPressBehavior",
} as const;
const CKEY = {
  press: "pressTapCount",
  double: "doublePressTapCount",
  long: "longPressTapCount",
} as const;

export const initialDraft = (): Draft => ({
  saved: null,
  map: null,
  selection: { layer: 0, index: 0, gesture: "press" },
  dirty: false,
});

/** The draft with an edited map. An edit that ends up at the saved keymap leaves nothing to save. */
const withMap = (d: Draft, map: HostKeymap): Draft => ({
  ...d,
  map,
  dirty: !d.saved || !sameKeymap(map, d.saved),
});

/** Which pages have unsaved changes. */
export const unsavedParts = ({ dirty, map, saved }: Draft) => ({
  keymap: dirty && !!map && !!saved && !sameKeys(map, saved),
  lights: dirty && !!map && !!saved && !sameLights(map, saved),
});

/** A new saved config arrived: with unsaved changes, only update `saved` and leave the draft alone. */
export function loadSaved(d: Draft, map: HostKeymap): Draft {
  return withMap({ ...d, saved: clone(map) }, d.dirty && d.map ? d.map : clone(map));
}
export const select = (d: Draft, selection: Selection): Draft => ({ ...d, selection });
export const revert = (d: Draft): Draft => ({
  ...d,
  map: d.saved ? clone(d.saved) : null,
  dirty: false,
});
export const markSaved = (d: Draft): Draft => ({
  ...d,
  saved: d.map ? clone(d.map) : null,
  dirty: false,
});

export function controlAt(
  map: HostKeymap,
  layer: number,
  index: number,
): ControlActionMap | undefined {
  if (layer === 0) return map.controls.find((c) => c.index === index);
  return map.layers?.find((l) => l.id === layer)?.controls.find((c) => c.index === index);
}

/** Whether a gesture on this layer does what it does on the base layer. */
export function isInherited(map: HostKeymap, { layer, index, gesture }: Selection): boolean {
  if (layer === 0) return false;
  const own = controlAt(map, layer, index);
  return !own || !!own.inheritedGestures?.includes(GKEY[gesture]);
}

/** The base layer with this layer's overrides applied; for display only. */
export function resolvedControl(map: HostKeymap, layer: number, index: number): ControlActionMap {
  const base = clone(map.controls.find((c) => c.index === index)!);
  const over = layer === 0 ? undefined : controlAt(map, layer, index);
  if (!over) return base;
  const inh = new Set(over.inheritedGestures ?? []);
  if (!inh.has("press"))
    Object.assign(base, {
      press: over.press,
      pressAction: over.pressAction,
      pressBehavior: over.pressBehavior,
      pressTapCount: over.pressTapCount,
    });
  if (!inh.has("doublePress"))
    Object.assign(base, {
      doublePress: over.doublePress,
      doublePressAction: over.doublePressAction,
      doublePressBehavior: over.doublePressBehavior,
      doublePressTapCount: over.doublePressTapCount,
    });
  if (!inh.has("longPress"))
    Object.assign(base, {
      longPress: over.longPress,
      longPressAction: over.longPressAction,
      longPressBehavior: over.longPressBehavior,
      longPressTapCount: over.longPressTapCount,
    });
  return base;
}

/** Get the writable control record; on a non-base layer without one, create a fully transparent override. */
function writable(map: HostKeymap, layer: number, index: number): ControlActionMap {
  if (layer === 0) return map.controls.find((c) => c.index === index)!;
  map.layers ??= [];
  let l = map.layers.find((x) => x.id === layer);
  if (!l) {
    l = { id: layer, controls: [] };
    map.layers.push(l);
    map.layers.sort((a, b) => a.id - b.id);
  }
  let c = l.controls.find((x) => x.index === index);
  if (!c) {
    c = {
      index,
      press: [{ type: 2, code: 0 }],
      inheritedGestures: ["press", "doublePress", "longPress"],
    };
    l.controls.push(c);
  }
  return c;
}

function mutate(d: Draft, f: (map: HostKeymap, c: ControlActionMap, g: Gesture) => boolean): Draft {
  if (!d.map) return d;
  const { layer, index, gesture } = d.selection;
  if (isRotation(index) && gesture !== "press") return d;
  const map = clone(d.map);
  const c = writable(map, layer, index);
  if (!f(map, c, gesture)) return d;
  return withMap(d, map);
}
const uninherit = (c: ControlActionMap, g: Gesture) => {
  c.inheritedGestures = (c.inheritedGestures ?? []).filter((x) => x !== GKEY[g]);
  if (!c.inheritedGestures.length) delete c.inheritedGestures;
};

export const assignEntries = (d: Draft, entries: KeyEntry[]) =>
  mutate(d, (_m, c, g) => {
    uninherit(c, g);
    c[GKEY[g]] = entries;
    delete c[AKEY[g]];
    return true;
  });
export const assignAction = (d: Draft, action: HostAction) =>
  mutate(d, (_m, c, g) => {
    // Layer switches can only go on keys and the knob press; MO also cannot go on a double press (same as Rust's validation).
    if (isLayerAction(action) && isRotation(d.selection.index)) return false;
    if ("momentaryLayer" in action && g === "double") return false;
    uninherit(c, g);
    c[AKEY[g]] = action;
    if (g !== "press") delete c[GKEY[g]];
    return true;
  });
export const clearGesture = (d: Draft) =>
  mutate(d, (_m, c, g) => {
    uninherit(c, g);
    delete c[AKEY[g]];
    if (g === "press") c.press = [{ type: 2, code: 0 }];
    else delete c[GKEY[g]];
    return true;
  });
export const setTransparent = (d: Draft) =>
  mutate(d, (_m, c, g) => {
    if (d.selection.layer === 0) return false;
    delete c[AKEY[g]];
    if (g !== "press") delete c[GKEY[g]];
    const set = new Set(c.inheritedGestures ?? []);
    set.add(GKEY[g]);
    c.inheritedGestures = (["press", "doublePress", "longPress"] as const).filter((k) =>
      set.has(k),
    );
    return true;
  });
export const setBehavior = (d: Draft, b: Behavior) =>
  mutate(d, (_m, c, g) => {
    // Rotation has no release event and no "next press": neither hold nor toggle hold works (same as Rust's validation).
    if (isRotation(d.selection.index) && (b === "hold" || b === "toggle")) return false;
    if (g === "double" && b === "hold") return false;
    c[BKEY[g]] = b;
    return true;
  });
export const setTapCount = (d: Draft, n: number) =>
  mutate(d, (_m, c, g) => {
    c[CKEY[g]] = Math.min(20, Math.max(2, Math.round(n)));
    return true;
  });

// ---- Per-layer backlight ----

export const DEFAULT_LIGHTING: LayerLighting = {
  lights: Array.from({ length: 4 }, () => ({ mode: "off" as const, brightness: 0 })),
};

/** The layer's own record, else Layer 0's record, else null (lights untouched). */
export function effectiveLighting(map: HostKeymap, layer: number): LayerLighting | null {
  const own = layer === 0 ? map.lighting : map.layers?.find((l) => l.id === layer)?.lighting;
  return own ?? map.lighting ?? null;
}
export const hasOwnLighting = (map: HostKeymap, layer: number): boolean =>
  !!(layer === 0 ? map.lighting : map.layers?.find((l) => l.id === layer)?.lighting);

/** Change one light on the current layer; if the layer has no record, first create one from the effective backlight (or all off). */
export function setLightEffect(d: Draft, light: number, patch: Partial<LightEffect>): Draft {
  if (!d.map || light < 0 || light > 3) return d;
  const map = clone(d.map);
  const layer = d.selection.layer;
  const record: LayerLighting = clone(effectiveLighting(map, layer) ?? DEFAULT_LIGHTING);
  const cur = record.lights[light]!;
  record.lights[light] = {
    mode: patch.mode ?? cur.mode,
    brightness: Math.min(20, Math.max(0, Math.round(patch.brightness ?? cur.brightness))),
  };
  writeLighting(map, layer, record);
  return withMap(d, map);
}

/** Set all four lights of the current layer. */
export function setLighting(d: Draft, lighting: LayerLighting): Draft {
  if (!d.map) return d;
  const map = clone(d.map);
  writeLighting(map, d.selection.layer, clone(lighting));
  return withMap(d, map);
}

/** Whether a control lights up while its toggle hold is on, on every layer. */
export function setToggleHoldLights(d: Draft, on: boolean): Draft {
  if (!d.map) return d;
  const map = clone(d.map);
  if (on) map.toggleHoldLights = true;
  else delete map.toggleHoldLights;
  return withMap(d, map);
}

/** Non-base layers: follow Layer 0 = delete this layer's record; don't follow = create one from the effective backlight. */
export function setFollowBase(d: Draft, follow: boolean): Draft {
  if (!d.map || d.selection.layer === 0) return d;
  const map = clone(d.map);
  const layer = d.selection.layer;
  if (follow) {
    const l = map.layers?.find((x) => x.id === layer);
    if (!l?.lighting) return d;
    delete l.lighting;
    if (!l.controls.length) map.layers = map.layers!.filter((x) => x.id !== layer);
    if (map.layers && !map.layers.length) delete map.layers;
  } else {
    if (hasOwnLighting(map, layer)) return d;
    writeLighting(map, layer, clone(effectiveLighting(map, layer) ?? DEFAULT_LIGHTING));
  }
  return withMap(d, map);
}

function writeLighting(map: HostKeymap, layer: number, record: LayerLighting) {
  if (layer === 0) {
    map.lighting = record;
    return;
  }
  map.layers ??= [];
  let l = map.layers.find((x) => x.id === layer);
  if (!l) {
    l = { id: layer, controls: [] };
    map.layers.push(l);
    map.layers.sort((a, b) => a.id - b.id);
  }
  l.lighting = record;
}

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
  if (i >= 0) map.halos[i] = clone(halo);
  else map.halos.push(clone(halo));
  return withMap(d, map);
}

const GESTURE_NAME = {
  press: "Press",
  double: "Double",
  long: "Long press",
} as const satisfies Record<Gesture, Key>;

/** Which gesture actions satisfy isRef: base layer first, then the other layers; with includeHalos, halo slots are scanned too. Labels are in the current language. */
function actionReferences(
  map: HostKeymap,
  isRef: (a: HostAction | null | undefined) => boolean,
  includeHalos: boolean,
): string[] {
  const refs: string[] = [];
  const scan = (controls: ControlActionMap[], prefix: string) => {
    for (const c of controls) {
      const known = CONTROL_NAMES[c.index];
      const name = known ? t(known) : t("Control {n}", { n: c.index });
      if (isRef(c.pressAction)) refs.push(`${prefix}${name} › ${t(GESTURE_NAME.press)}`);
      if (isRef(c.doublePressAction)) refs.push(`${prefix}${name} › ${t(GESTURE_NAME.double)}`);
      if (isRef(c.longPressAction)) refs.push(`${prefix}${name} › ${t(GESTURE_NAME.long)}`);
    }
  };
  scan(map.controls, "");
  if (includeHalos)
    for (const h of map.halos ?? [])
      h.options.forEach((o, i) => {
        if (isRef(o.action)) refs.push(t("Halo “{name}” slot {n}", { name: h.name, n: i + 1 }));
      });
  for (const l of map.layers ?? []) scan(l.controls, `${t("Layer")} ${l.id} › `);
  return refs;
}

/** What uses this halo: base-layer gesture actions, other halos' slots, and each layer's gesture actions. */
export function haloReferences(map: HostKeymap, id: string): string[] {
  return actionReferences(map, (a) => !!a && "halo" in a && a.halo._0 === id, true);
}

export function deleteHalo(d: Draft, id: string): { draft: Draft; blockedBy: string[] } {
  if (!d.map) return { draft: d, blockedBy: [] };
  const blockedBy = haloReferences(d.map, id);
  if (blockedBy.length) return { draft: d, blockedBy };
  const map = clone(d.map);
  map.halos = (map.halos ?? []).filter((h) => h.id !== id);
  if (!map.halos.length) delete map.halos;
  return { draft: withMap(d, map), blockedBy: [] };
}

/** Actions allowed in a halo option: no library references, no layer switches, not this halo itself (same as Rust's Halo::validate). */
export function haloActionAllowed(action: HostAction, editingId: string | null): boolean {
  if ("library" in action || isLayerAction(action)) return false;
  if ("halo" in action && action.halo._0 === editingId) return false;
  return true;
}

// ---- Action library (apps / macros) ----

export const newUuid = (): string => crypto.randomUUID();

const kindOf = (item: NamedHostAction): "application" | "macro" | null =>
  "application" in item.action ? "application" : "macro" in item.action ? "macro" : null;

/** Library items of one kind, sorted by slot. */
export function libraryItems(map: HostKeymap, kind: "application" | "macro"): NamedHostAction[] {
  return (map.actionLibrary ?? [])
    .filter((i) => kindOf(i) === kind)
    .sort((a, b) => a.slot - b.slot);
}

/** The lowest free slot 0–15 among items of the same kind; null when full. */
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
  if (i >= 0) map.actionLibrary[i] = clone(item);
  else map.actionLibrary.push(clone(item));
  return withMap(d, map);
}

export const findLibraryItem = (d: Draft, id: string | null): NamedHostAction | null =>
  d.map?.actionLibrary?.find((i) => i.id === id) ?? null;

/** Save an edited library item, or add a new one (`existing` is null) in the next free slot; null when all slots of its kind are taken. */
export function saveLibraryItem(
  d: Draft,
  existing: NamedHostAction | null,
  kind: "application" | "macro",
  name: string,
  action: HostAction,
): { draft: Draft; id: string } | null {
  if (!d.map) return null;
  const slot = existing?.slot ?? nextSlot(d.map, kind);
  if (slot === null) return null;
  const id = existing?.id ?? newUuid();
  return { draft: upsertLibraryItem(d, { id, name: name.trim(), slot, action }), id };
}

/** What uses this library item: gesture actions on the base and other layers (halo options cannot reference the library, so they are not scanned). */
export function libraryReferences(map: HostKeymap, id: string): string[] {
  return actionReferences(map, (a) => !!a && "library" in a && a.library._0 === id, false);
}

export function deleteLibraryItem(d: Draft, id: string): { draft: Draft; blockedBy: string[] } {
  if (!d.map) return { draft: d, blockedBy: [] };
  const blockedBy = libraryReferences(d.map, id);
  if (blockedBy.length) return { draft: d, blockedBy };
  const map = clone(d.map);
  map.actionLibrary = (map.actionLibrary ?? []).filter((i) => i.id !== id);
  if (!map.actionLibrary.length) delete map.actionLibrary;
  return { draft: withMap(d, map), blockedBy: [] };
}
