import { isRotation, type ControlActionMap, type HostKeymap, type HostLayer } from "./keymap";

/** JSON with sorted object keys; null and missing fields are the same. */
function canonical(v: unknown): string {
  if (Array.isArray(v)) return `[${v.map(canonical).join()}]`;
  if (typeof v !== "object" || v === null) return JSON.stringify(v ?? null);
  const fields = Object.entries(v)
    .filter(([, x]) => x !== null && x !== undefined)
    .sort(([a], [b]) => (a < b ? -1 : 1));
  return `{${fields.map(([k, x]) => `${JSON.stringify(k)}:${canonical(x)}`).join()}}`;
}

/** A control with Rust's defaults filled in and the fields of transparent gestures, which have no effect, left out. */
function normalControl(c: ControlActionMap) {
  const inherited = new Set(c.inheritedGestures ?? []);
  const press = c.pressBehavior ?? "hold";
  return {
    index: c.index,
    press: !inherited.has("press") && {
      entries: c.press,
      action: c.pressAction,
      // A turn has no release, so hold is a single tap there.
      behavior: isRotation(c.index) && press === "hold" ? "tap" : press,
      count: c.pressTapCount ?? 2,
    },
    double: !inherited.has("doublePress") && {
      entries: c.doublePress,
      action: c.doublePressAction,
      behavior: c.doublePressBehavior ?? "tap",
      count: c.doublePressTapCount ?? 2,
    },
    long: !inherited.has("longPress") && {
      entries: c.longPress,
      action: c.longPressAction,
      behavior: c.longPressBehavior ?? "hold",
      count: c.longPressTapCount ?? 2,
    },
  };
}

const normalControls = (controls: ControlActionMap[]) =>
  controls.map(normalControl).sort((a, b) => a.index - b.index);

/** A layer without its fully transparent controls. */
const normalLayer = (l: HostLayer) => ({
  id: l.id,
  controls: normalControls(l.controls).filter((c) => c.press || c.double || c.long),
  lighting: l.lighting,
});

const normalMap = (map: HostKeymap) => ({
  ...map,
  controls: normalControls(map.controls),
  layers: (map.layers ?? [])
    .map(normalLayer)
    .filter((l) => l.controls.length || l.lighting)
    .sort((a, b) => a.id - b.id),
  halos: map.halos ?? [],
  actionLibrary: map.actionLibrary ?? [],
  toggleHoldLights: !!map.toggleHoldLights,
});

/** Whether two keymaps light the device the same way. */
export function sameLights(a: HostKeymap, b: HostKeymap): boolean {
  const lights = (map: HostKeymap) => ({
    base: map.lighting,
    toggleHold: !!map.toggleHoldLights,
    layers: Object.fromEntries((map.layers ?? []).map((l) => [l.id, l.lighting])),
  });
  return canonical(lights(a)) === canonical(lights(b));
}

/** Whether two keymaps do the same apart from their lights. */
export function sameKeys(a: HostKeymap, b: HostKeymap): boolean {
  const unlit = (map: HostKeymap): HostKeymap => ({
    ...map,
    lighting: null,
    toggleHoldLights: false,
    layers: (map.layers ?? []).map((l) => ({ ...l, lighting: null })),
  });
  return sameKeymap(unlit(a), unlit(b));
}

/** Whether two keymaps do the same, however their defaults are written. */
export const sameKeymap = (a: HostKeymap, b: HostKeymap): boolean =>
  canonical(normalMap(a)) === canonical(normalMap(b));
