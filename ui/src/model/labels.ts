import {
  actionKind,
  actionValue,
  LAYER_ACTIONS,
  type LayerActionKind,
  type HostAction,
  type KeyEntry,
  type Halo,
  type ApplicationTarget,
  type PointerDelta,
  type ScrollDelta,
  type NamedHostAction,
} from "./keymap";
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
};
/** Key names that are translated. */
const TRANSLATED: Record<number, Key> = {
  0x00: "None",
  0x01: "Invalid",
  0xe0: "Left Control",
  0xe1: "Left Shift",
  0xe2: "Left Alt",
  0xe3: "Left Super",
  0xe4: "Right Control",
  0xe5: "Right Shift",
  0xe6: "Right Alt",
  0xe7: "Right Super",
};
const MOUSE: Key[] = [
  "Left button",
  "Right button",
  "Middle button",
  "Mouse 4",
  "Mouse 5",
  "Wheel ↑",
  "Wheel ↓",
];
const MOD_SYMBOL: Record<number, string> = { 0xe0: "⌃", 0xe1: "⇧", 0xe2: "⌥", 0xe3: "⌘" };

export function keyName(e: KeyEntry): string {
  if (e.type === 7)
    return MOUSE[e.code]
      ? t(MOUSE[e.code]!)
      : `${t("Mouse")} 0x${e.code.toString(16).padStart(2, "0")}`;
  if (e.type !== 2) return `${t("type ")}${e.type} 0x${e.code.toString(16).padStart(2, "0")}`;
  const c = e.code;
  if (TRANSLATED[c]) return t(TRANSLATED[c]!);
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
  const mods = active
    .filter((e) => e.type === 2 && MOD_SYMBOL[e.code])
    .map((e) => MOD_SYMBOL[e.code])
    .join("");
  const rest = active
    .filter((e) => !(e.type === 2 && MOD_SYMBOL[e.code]))
    .map(keyName)
    .join(" + ");
  return mods && rest ? `${mods}${rest}` : mods || rest;
}

/** Writes a delta as direction arrows plus values, e.g. `→20 ↓5`; shared by pointer moves and scrolling. */
const arrows = ({ dx, dy }: { dx: number; dy: number }) =>
  [
    dx ? `${dx > 0 ? "→" : "←"}${Math.abs(dx)}` : "",
    dy ? `${dy > 0 ? "↓" : "↑"}${Math.abs(dy)}` : "",
  ]
    .filter(Boolean)
    .join(" ");

/** Display text of an action; `halos` / `library` are used to resolve references to names. */
/** "Switch to X"; a template because Japanese puts the name first. */
export const switchTo = (name: string) => t("Switch to {name}", { name });

export function actionLabel(
  a: HostAction | null,
  entries?: KeyEntry[] | null,
  halos?: Halo[],
  library?: NamedHostAction[],
): string {
  if (!a) return entries ? entriesLabel(entries) : t("None");
  switch (actionKind(a)) {
    case "keyboard":
      return entriesLabel(actionValue<KeyEntry[]>(a));
    case "application":
      return switchTo(actionValue<ApplicationTarget>(a).name);
    case "macro":
      return t("Macro ({n} steps)", { n: actionValue<unknown[]>(a).length });
    case "library": {
      const id = actionValue<string>(a);
      const item = library?.find((i) => i.id === id);
      if (!item) return `${t("Library")} ${String(id).slice(0, 8)}`;
      if ("application" in item.action) return switchTo(item.name);
      return t("Macro “{name}”", { name: item.name });
    }
    case "momentaryLayer":
    case "toggleLayer":
    case "toLayer":
    case "oneShotLayer":
      return `${LAYER_ACTIONS[actionKind(a) as LayerActionKind]}(${actionValue<number>(a)})`;
    case "pointerMove":
      return `${t("Pointer")} ${arrows(actionValue<PointerDelta>(a))}`;
    case "scroll":
      return `${t("Scroll")} ${arrows(actionValue<ScrollDelta>(a))}`;
    case "halo": {
      const id = actionValue<string>(a);
      const name = halos?.find((h) => h.id === id)?.name ?? id;
      return t("Halo “{name}”", { name });
    }
    default:
      return t("Complex action");
  }
}
