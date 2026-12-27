// Types mirroring Rust's HostKeymap one to one; the frontend only reads and writes this shape and does no semantic validation (that happens in Rust).
export type KeyEntry = { type: number; code: number };
export type ApplicationTarget = { bundleIdentifier: string; path: string; name: string };
export type PointerDelta = { dx: number; dy: number };
/** Wheel notches, in screen coordinates: positive dy is down, positive dx is right; 1–10 in each direction. */
export type ScrollDelta = { dx: number; dy: number };
export const MAX_SCROLL_NOTCHES = 10;
/** Rust's enum encoding: `{ name: { _0: value } }`, with exactly one name. */
type Tagged<Values> = { [K in keyof Values]: { [N in K]: { _0: Values[K] } } }[keyof Values];
export type MacroStep = Tagged<{
  keyboard: KeyEntry[];
  application: ApplicationTarget;
  delay: number;
}>;
/**
 * The known actions. A keymap written by a newer version may hold others; they
 * are kept as they are and shown as "Other action".
 */
export type HostAction = Tagged<{
  keyboard: KeyEntry[];
  application: ApplicationTarget;
  macro: MacroStep[];
  library: string;
  momentaryLayer: number;
  toggleLayer: number;
  toLayer: number;
  oneShotLayer: number;
  pointerMove: PointerDelta;
  scroll: ScrollDelta;
  halo: string;
}>;
export type Behavior = "hold" | "tap" | "burst" | "toggle";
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
/** With the last three the light is off until its control is pressed, its toggle hold is on, or the
 * knob turns. */
export type LightMode = "off" | "solid" | "breathe" | "press" | "toggleHold" | "turn";
export type LightEffect = { mode: LightMode; brightness: number };
/** Four lights: key 1, key 2, key 3, knob. */
export type LayerLighting = { lights: LightEffect[] };
/** Key 1 has an entry in the record too, but on the AU05 its light never lights. */
export const hasLight = (light: number) => light !== 0;
export type HostLayer = {
  id: number;
  controls: ControlActionMap[];
  lighting?: LayerLighting | null;
};
export type NamedHostAction = { id: string; name: string; slot: number; action: HostAction };
export type HaloOption = { label: string; action: HostAction };
export type Halo = { id: string; name: string; options: HaloOption[] };
export type HostKeymap = {
  version: number;
  controls: ControlActionMap[];
  layers?: HostLayer[];
  actionLibrary?: NamedHostAction[];
  halos?: Halo[];
  lighting?: LayerLighting | null;
  doublePressWindow: number;
  longPressThreshold: number;
};

export function actionKind(a: HostAction): string {
  return Object.keys(a)[0] ?? "unknown";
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
export const effectiveAction = (c: ControlActionMap, g: Gesture): HostAction | null =>
  g === "press" ? effectivePress(c) : g === "double" ? effectiveDouble(c) : effectiveLong(c);
/** Whether a control has a toggle hold on any layer: it outlives layer changes, so all of them count. */
export const hasToggleHold = (map: HostKeymap, index: number): boolean =>
  [map, ...(map.layers ?? [])].some(({ controls }) =>
    controls.some(
      (c) =>
        c.index === index &&
        (c.pressBehavior === "toggle" ||
          (c.doublePressBehavior === "toggle" && !!effectiveDouble(c)) ||
          (c.longPressBehavior === "toggle" && !!effectiveLong(c))),
    ),
  );
export const isRotation = (index: number) => index === 4 || index === 5;

/** The four layer-switch actions; in QMK terms MO, TG, TO and OSL. */
export const LAYER_ACTIONS = ["momentaryLayer", "toggleLayer", "toLayer", "oneShotLayer"] as const;
export type LayerActionKind = (typeof LAYER_ACTIONS)[number];
export const isLayerAction = (a: HostAction): boolean =>
  (LAYER_ACTIONS as readonly string[]).includes(actionKind(a));
export const layerAction = (kind: LayerActionKind, layer: number): HostAction =>
  ({ [kind]: { _0: layer } }) as HostAction;

/** What identifies the app of a library item (see ApplicationTarget); empty for other items. */
export const appIdOf = ({ action }: NamedHostAction): string =>
  "application" in action ? action.application._0.bundleIdentifier : "";
