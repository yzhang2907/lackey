import { describe, it, expect } from "vitest";
import { readFileSync } from "node:fs";
import { join } from "node:path";

const css = readFileSync(join(__dirname, "../../app.css"), "utf8");
type Rgba = [number, number, number, number];

function parse(value: string): Rgba {
  const hex = /^#([0-9a-f]{6})$/i.exec(value);
  if (hex) {
    const n = parseInt(hex[1]!, 16);
    return [n >> 16, (n >> 8) & 255, n & 255, 1];
  }
  const rgba = /^rgba\((\d+), (\d+), (\d+), ([\d.]+)\)$/.exec(value);
  if (!rgba) throw new Error(`not a colour: ${value}`);
  return rgba.slice(1).map(Number) as Rgba;
}
/** The colours of every block whose selector passes the filter; later ones win. */
function colours(use: (selector: string) => boolean): Record<string, Rgba> {
  const out: Record<string, Rgba> = {};
  for (const [, selector, body] of css
    .replace(/\/\*[\s\S]*?\*\//g, "")
    .matchAll(/([^{}]+)\{([^{}]*)\}/g))
    if (use(selector!.trim()))
      for (const [, name, value] of body!.matchAll(/--([\w-]+):\s*(#\w+|rgba\([^)]*\));/g))
        out[name!] = parse(value!);
  return out;
}
const dark = colours((s) => s === ":root");
const lightOnly = colours((s) => s.startsWith(':root[data-theme="light"]'));
const light = { ...dark, ...lightOnly };

const over = (top: Rgba, below: Rgba): Rgba => [
  ...([0, 1, 2].map((i) => top[i]! * top[3] + below[i]! * (1 - top[3])) as [
    number,
    number,
    number,
  ]),
  1,
];
const luminance = (c: Rgba) => {
  const [r, g, b] = c.slice(0, 3).map((v) => {
    const s = v / 255;
    return s <= 0.04045 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * r! + 0.7152 * g! + 0.0722 * b!;
};
const contrast = (a: Rgba, b: Rgba) => {
  const [hi, lo] = [luminance(a), luminance(b)].sort((x, y) => y - x);
  return (hi! + 0.05) / (lo! + 0.05);
};

/** Text colour, and what it is drawn on: a surface, or an overlay on a surface. */
const TEXT: [string, string[]][] = [
  [
    "text",
    ["page", "card", "field", "popover", "control", "control-hover", "track", "selected/page"],
  ],
  ["text-2", ["page", "hover/page"]],
  [
    "muted",
    ["page", "card", "field", "popover", "control", "track", "hover/page", "selected/card"],
  ],
  ["on-accent", ["accent", "accent-hover", "knob"]],
  ["ok", ["track", "control"]],
  ["warn", ["page"]],
  ["bad", ["page", "card", "popover", "bad-soft/page"]],
];
/** Marks that are not text need less: WCAG 1.4.11. */
const MARKS: [string, string[]][] = [
  ["accent", ["page", "card", "popover", "control", "track"]],
  ["knob", ["page", "card", "control"]],
  ["top-key", ["page", "card", "control"]],
  ["middle-key", ["page", "card", "control"]],
  ["bottom-key", ["page", "card", "control"]],
  ["ok", ["page"]],
];
const ON_PICTURE = ["device-knob", "device-top-key", "device-middle-key", "device-bottom-key"];

describe.each([
  ["dark", dark],
  ["light", light],
])("%s theme", (_name, theme) => {
  const surface = (name: string) => {
    const [top, below] = name.split("/") as [string, string?];
    return below ? over(theme[top]!, theme[below]!) : theme[top]!;
  };
  const low = (pairs: [string, string[]][], min: number) =>
    pairs.flatMap(([fg, on]) =>
      on
        .map((bg) => [`${fg} on ${bg}`, contrast(theme[fg]!, surface(bg))] as const)
        .filter(([, ratio]) => ratio < min)
        .map(([pair, ratio]) => `${pair}: ${ratio.toFixed(2)}`),
    );
  it("has readable text on every surface", () => {
    expect(low(TEXT, 4.5)).toEqual([]);
  });
  it("has visible marks on every surface", () => {
    expect(low(MARKS, 3)).toEqual([]);
  });
  it("makes surfaces lighter towards the viewer", () => {
    const steps = ["page", "card", "popover"].map((s) => luminance(theme[s]!));
    expect(steps).toEqual([...steps].sort((a, b) => a - b));
  });
});

it("has visible outlines on the device picture", () => {
  // The lightest part of the picture, the face of a key.
  const face = parse("#f4f4f4");
  expect(ON_PICTURE.filter((name) => contrast(dark[name]!, face) < 3)).toEqual([]);
});

it("gives the light theme its own value for every colour except the device picture's", () => {
  const shared = Object.keys(dark).filter((name) => !(name in lightOnly));
  expect(shared).toEqual([...ON_PICTURE, "device-hover", "lamp", "lamp-glow"]);
});
