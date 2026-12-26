import type { Halo, HostAction } from "./keymap";
import { clone } from "../lib/clone";
import { t } from "../lib/i18n";

/** One slot in the editor; a null `action` means an empty slot (not written to the config). */
export type Slot = { label: string; action: HostAction | null };
export const SLOT_COUNT = 8;
const empty = (): Slot => ({ label: "", action: null });

export function slotsFrom(halo: Halo | null): Slot[] {
  const slots = Array.from({ length: SLOT_COUNT }, empty);
  halo?.options.slice(0, SLOT_COUNT).forEach((o, i) => {
    slots[i] = { label: o.label, action: clone(o.action) };
  });
  return slots;
}

export function haloFrom(id: string, name: string, slots: Slot[]): Halo {
  return {
    id,
    name: name.trim(),
    options: slots
      .filter((s) => s.action)
      .map((s) => ({ label: s.label.trim(), action: s.action! })),
  };
}

/** Validation messages, in the language active at the time of the call. */
export function haloProblems(name: string, slots: Slot[]): string[] {
  const problems: string[] = [];
  const n = name.trim();
  if (!n) problems.push(t("Name is required"));
  else if ([...n].length > 80) problems.push(t("Name must be 80 characters or fewer"));
  if (!slots.some((s) => s.action)) problems.push(t("At least one slot needs an action"));
  slots.forEach((s, i) => {
    if (!s.action) return;
    if (!s.label.trim()) problems.push(t("Slot {n} has an action but no name", { n: i + 1 }));
    else if ([...s.label.trim()].length > 80)
      problems.push(t("The name of slot {n} must be 80 characters or fewer", { n: i + 1 }));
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
