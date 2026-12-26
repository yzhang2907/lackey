import { platform, type Platform } from "../lib/platform";
import type { HostAction, KeyEntry, Halo, NamedHostAction } from "./keymap";
import { t, type Key } from "../lib/i18n";

// The names below are i18n keys; callers pass them through t(). Tables are in lib/i18n.ts.

export const CONTROL_NAMES = [
  "Top key",
  "Middle key",
  "Bottom key",
  "Knob press",
  "Turn right",
  "Turn left",
] as const satisfies readonly Key[];
export const LIGHT_NAMES = [
  "Top key",
  "Middle key",
  "Bottom key",
  "Knob",
] as const satisfies readonly Key[];
/** Key legends, the same in every language. Not passed through t(): "Delete" here is the key, not the UI verb. */
const SPECIAL: Record<number, string> = {
  0x28: "Enter",
  0x29: "Esc",
  0x2a: "⌫",
  0x2b: "Tab",
  0x2c: "Space",
  0x2d: "−",
  0x2e: "=",
  0x2f: "[",
  0x30: "]",
  0x31: "\\",
  0x32: "Non-US #",
  0x33: ";",
  0x34: "'",
  0x35: "`",
  0x36: ",",
  0x37: ".",
  0x38: "/",
  0x39: "Caps Lock",
  0x46: "Print Screen",
  0x47: "Scroll Lock",
  0x48: "Pause",
  0x49: "Insert",
  0x4a: "Home",
  0x4b: "Page Up",
  0x4c: "Delete",
  0x4d: "End",
  0x4e: "Page Down",
  0x4f: "→",
  0x50: "←",
  0x51: "↓",
  0x52: "↑",
  0x53: "Num Lock",
  0x54: "KP /",
  0x55: "KP *",
  0x56: "KP −",
  0x57: "KP +",
  0x58: "KP Enter",
  0x62: "KP 0",
  0x63: "KP .",
  0x65: "Menu",
  // An error code in the HID standard, which Lackey sends as Fn.
  0x01: "Fn",
};
/** Key names that are translated. */
const TRANSLATED: Record<number, Key> = {
  0x00: "None",
  0xe0: "Left Control",
  0xe1: "Left Shift",
  0xe4: "Right Control",
  0xe5: "Right Shift",
};
const MOUSE: Key[] = [
  "Left button",
  "Right button",
  "Middle button",
  "Mouse 4",
  "Mouse 5",
  "Wheel up",
  "Wheel down",
];
/** The modifiers whose names depend on the system, and the short names of the left ones in a combo. */
const MODIFIERS: Record<Platform, { names: Record<number, Key>; short: Record<number, string> }> = {
  macos: {
    names: {
      0xe2: "Left Option",
      0xe3: "Left Command",
      0xe6: "Right Option",
      0xe7: "Right Command",
    },
    short: { 0xe0: "⌃", 0xe1: "⇧", 0xe2: "⌥", 0xe3: "⌘" },
  },
  windows: {
    names: { 0xe2: "Left Alt", 0xe3: "Left Win", 0xe6: "Right Alt", 0xe7: "Right Win" },
    short: { 0xe0: "Ctrl + ", 0xe1: "Shift + ", 0xe2: "Alt + ", 0xe3: "Win + " },
  },
  linux: {
    names: { 0xe2: "Left Alt", 0xe3: "Left Super", 0xe6: "Right Alt", 0xe7: "Right Super" },
    short: { 0xe0: "Ctrl + ", 0xe1: "Shift + ", 0xe2: "Alt + ", 0xe3: "Super + " },
  },
};

export function keyName(e: KeyEntry): string {
  if (e.type === 7)
    return MOUSE[e.code]
      ? t(MOUSE[e.code]!)
      : `${t("Mouse")} 0x${e.code.toString(16).padStart(2, "0")}`;
  if (e.type !== 2) return `${t("type ")}${e.type} 0x${e.code.toString(16).padStart(2, "0")}`;
  const c = e.code;
  const name = TRANSLATED[c] ?? MODIFIERS[platform()].names[c];
  if (name) return t(name);
  if (SPECIAL[c]) return SPECIAL[c]!;
  if (c >= 0x04 && c <= 0x1d) return String.fromCharCode(65 + c - 4);
  if (c >= 0x1e && c <= 0x27) return String((c - 0x1d) % 10);
  if (c >= 0x3a && c <= 0x45) return `F${c - 0x39}`;
  if (c >= 0x59 && c <= 0x61) return `KP ${c - 0x58}`;
  if (c >= 0x68 && c <= 0x73) return `F${c - 0x68 + 13}`;
  return `0x${c.toString(16).padStart(2, "0")}`;
}

export function entriesLabel(entries: KeyEntry[]): string {
  const active = entries.filter((e) => !(e.type === 2 && e.code === 0));
  if (!active.length) return t("None");
  const { short } = MODIFIERS[platform()];
  const mods = active
    .filter((e) => e.type === 2 && short[e.code])
    .map((e) => short[e.code])
    .join("");
  const rest = active
    .filter((e) => !(e.type === 2 && short[e.code]))
    .map(keyName)
    .join(" + ");
  // Modifiers alone have nothing to be joined to.
  return rest ? mods + rest : mods.replace(/ \+ $/, "");
}

/** The label of a key stored on the device, where a lone 0x01 means that no key is stored. */
export function storedKeyLabel(entries: [type: number, code: number][]): string {
  const [first] = entries;
  if (entries.length === 1 && first![0] === 2 && first![1] === 0x01) return t("None");
  return entriesLabel(entries.map(([type, code]) => ({ type, code })));
}

/** Writes a delta as direction arrows plus values, e.g. `→20 ↓5`; shared by pointer moves and scrolling. */
const arrows = ({ dx, dy }: { dx: number; dy: number }) =>
  [
    dx ? `${dx > 0 ? "→" : "←"}${Math.abs(dx)}` : "",
    dy ? `${dy > 0 ? "↓" : "↑"}${Math.abs(dy)}` : "",
  ]
    .filter(Boolean)
    .join(" ");

/** "Switch to X"; a template because Japanese puts the name first. */
export const switchTo = (name: string) => t("Switch to {name}", { name });

/** Display text of an action; `halos` / `library` are used to resolve references to names. */
export function actionLabel(
  a: HostAction | null,
  entries?: KeyEntry[] | null,
  halos?: Halo[],
  library?: NamedHostAction[],
): string {
  if (!a) return entries ? entriesLabel(entries) : t("None");
  if ("keyboard" in a) return entriesLabel(a.keyboard._0);
  if ("application" in a) return switchTo(a.application._0.name);
  if ("macro" in a) return t("Macro ({n} steps)", { n: a.macro._0.length });
  if ("library" in a) {
    const id = a.library._0;
    const item = library?.find((i) => i.id === id);
    if (!item) return `${t("Library")} ${id.slice(0, 8)}`;
    if ("application" in item.action) return switchTo(item.name);
    return t("Macro “{name}”", { name: item.name });
  }
  if ("momentaryLayer" in a) return t("Layer {n} while held", { n: a.momentaryLayer._0 });
  if ("toggleLayer" in a) return t("Layer {n} on or off", { n: a.toggleLayer._0 });
  if ("toLayer" in a) return t("Switch to layer {n}", { n: a.toLayer._0 });
  if ("oneShotLayer" in a) return t("Layer {n} for next press", { n: a.oneShotLayer._0 });
  if ("pointerMove" in a) return `${t("Pointer")} ${arrows(a.pointerMove._0)}`;
  if ("scroll" in a) return `${t("Scroll")} ${arrows(a.scroll._0)}`;
  if ("halo" in a) {
    const id = a.halo._0;
    return t("Halo “{name}”", { name: halos?.find((h) => h.id === id)?.name ?? id });
  }
  return t("Other action");
}
