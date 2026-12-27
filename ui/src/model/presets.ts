import type { Key } from "../lib/i18n";
import { hasLight, type LayerLighting, type LightEffect } from "./keymap";

export type LightPreset = { name: Key; lighting: LayerLighting };

const OFF: LightEffect = { mode: "off", brightness: 0 };
const SOLID: LightEffect = { mode: "solid", brightness: 20 };
const preset = (name: Key, keys: LightEffect, knob: LightEffect): LightPreset => ({
  name,
  lighting: { lights: [OFF, keys, keys, knob] },
});

/** Ready-made settings for the four lights of a layer. */
export const LIGHT_PRESETS: LightPreset[] = [
  preset("Off", OFF, OFF),
  preset("Dim", { mode: "solid", brightness: 4 }, { mode: "solid", brightness: 4 }),
  preset("Solid", SOLID, SOLID),
  preset("Breathe", { mode: "breathe", brightness: 20 }, { mode: "breathe", brightness: 20 }),
  preset("Knob only", OFF, SOLID),
  preset("Keys only", SOLID, OFF),
];

/** Whether two settings look the same; the brightness of a light that is off does not count. */
export const looksLike = (a: LayerLighting, b: LayerLighting): boolean =>
  a.lights.every((x, i) => {
    const y = b.lights[i]!;
    return (
      !hasLight(i) || (x.mode === y.mode && (x.mode === "off" || x.brightness === y.brightness))
    );
  });
