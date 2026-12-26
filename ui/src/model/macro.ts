import type { MacroStep, ApplicationTarget, KeyEntry } from "./keymap";
import { entriesLabel, switchTo } from "./labels";
import { t } from "../lib/i18n";

// Pure logic of the macro editor: step labels, validation (same as Rust's Macro::validate), immutable add / remove / move.
// Like haloProblems, validation messages are returned in the language active at the time of the call.

export type MacroStepKind = "keyboard" | "application" | "delay";
export const stepKind = (s: MacroStep): MacroStepKind => Object.keys(s)[0] as MacroStepKind;

export function stepLabel(step: MacroStep): string {
  if ("keyboard" in step)
    return entriesLabel((step as { keyboard: { _0: KeyEntry[] } }).keyboard._0);
  if ("application" in step)
    return switchTo((step as { application: { _0: ApplicationTarget } }).application._0.name);
  const s = (step as { delay: { _0: number } }).delay._0;
  return t("Wait {n} s", { n: s });
}

export function macroProblems(name: string, steps: MacroStep[]): string[] {
  const p: string[] = [];
  const n = name.trim();
  if (!n) p.push(t("Name is required"));
  else if ([...n].length > 80) p.push(t("Name must be 80 characters or fewer"));
  if (!steps.length) p.push(t("At least one step is required"));
  if (steps.length > 32) {
    p.push(t("At most 32 steps"));
    return p;
  }
  steps.forEach((s, i) => {
    if ("delay" in s) {
      const d = (s as { delay: { _0: number } }).delay._0;
      if (!Number.isFinite(d) || d < 0.05 || d > 10)
        p.push(t("Step {n}: the wait must be 0.05–10 s", { n: i + 1 }));
    }
    if ("keyboard" in s && !(s as { keyboard: { _0: KeyEntry[] } }).keyboard._0.length)
      p.push(t("Step {n} has no keys", { n: i + 1 }));
  });
  return p;
}

/** Swap step i with its neighbour; returns the same array unchanged when out of range. */
export function moveStep(steps: MacroStep[], i: number, delta: -1 | 1): MacroStep[] {
  const j = i + delta;
  if (j < 0 || j >= steps.length) return steps;
  const out = steps.slice();
  [out[i], out[j]] = [out[j]!, out[i]!];
  return out;
}
export const removeStep = (steps: MacroStep[], i: number): MacroStep[] =>
  steps.filter((_, k) => k !== i);
export const insertStep = (steps: MacroStep[], at: number, step: MacroStep): MacroStep[] => [
  ...steps.slice(0, at),
  step,
  ...steps.slice(at),
];
