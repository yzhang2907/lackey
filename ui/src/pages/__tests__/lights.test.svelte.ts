import { describe, it, expect, afterEach, beforeEach, vi } from "vitest";
import { mount, unmount, flushSync } from "svelte";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import Lights from "../Lights.svelte";
import { initialDraft, loadSaved, unsavedParts, type Draft } from "../../model/draft";
import type { HostKeymap } from "../../model/keymap";
import { setLang } from "../../lib/i18n";
import { resetMocks } from "../../lib/mock";
import { api, type UiSnapshot } from "../../lib/tauri";

const load = (name: string): HostKeymap =>
  JSON.parse(readFileSync(resolve(__dirname, `../../../../docs/examples/${name}.json`), "utf8"));
let app: ReturnType<typeof mount> | undefined;
beforeEach(() => {
  resetMocks();
  setLang("en");
});
afterEach(() => {
  if (app) unmount(app);
  app = undefined;
  document.body.innerHTML = "";
  vi.restoreAllMocks();
});
const settle = async () => {
  for (let i = 0; i < 2; i++) await new Promise((r) => setTimeout(r, 0));
  flushSync();
};
async function open(example = "layer-backlight", connected = true, edit?: (m: HostKeymap) => void) {
  const map = load(example);
  edit?.(map);
  const draft = $state<{ v: Draft }>({ v: loadSaved(initialDraft(), map) });
  const snapshot = { ...(await api.snapshot()), connected } as UiSnapshot;
  app = mount(Lights, {
    target: document.body,
    props: {
      snapshot,
      get draft() {
        return draft.v;
      },
      set draft(d: Draft) {
        draft.v = d;
      },
    },
  });
  await settle();
  return draft;
}
const q = <T extends Element>(sel: string) => document.querySelector(sel) as T;
const rows = () => [...document.querySelectorAll(".light")];
const click = (el: Element) => {
  (el as HTMLElement).click();
  flushSync();
};
const layer = (n: number) => click(q(`.seg button[data-value='${n}']`));

describe("Lights page", () => {
  it("has a row for each light in device order and writes the draft", async () => {
    const draft = await open();
    expect(rows().map((r) => r.firstElementChild!.textContent)).toEqual([
      "Knob",
      "Top key",
      "Middle key",
      "Bottom key",
    ]);
    click(rows()[3]!.querySelector("button[data-value=breathe]")!);
    expect(draft.v.map!.lighting!.lights[2]!.mode).toBe("breathe");
    expect(draft.v.dirty).toBe(true);
    expect(document.querySelectorAll(".device .spot[data-mode=breathe]")).toHaveLength(1);
  });
  it("greys out the top key, which has no visible light", async () => {
    await open("layer-backlight", true, (map) => {
      map.lighting!.lights[0] = { mode: "solid", brightness: 20 };
    });
    expect(rows()[1]!.textContent).toContain("This key has no light");
    expect(rows()[1]!.querySelectorAll("button")).toHaveLength(4);
    expect(rows()[1]!.querySelector("button:enabled, .on, input")).toBeNull();
    expect(q<HTMLElement>(".device .spot[data-control='0']").dataset.mode).toBe("off");
  });
  it("shows brightness as a percentage, and only for a light that is on", async () => {
    const draft = await open();
    const slider = rows()[2]!.querySelector("input")!;
    slider.value = "12";
    slider.dispatchEvent(new Event("input", { bubbles: true }));
    flushSync();
    expect(draft.v.map!.lighting!.lights[1]!.brightness).toBe(12);
    expect(rows()[2]!.querySelector("output")!.textContent).toBe("60%");
    click(rows()[2]!.querySelector("button[data-value=off]")!);
    expect(rows()[2]!.querySelector("input")).toBeNull();
  });
  it("selects no mode until a light is set for the first time", async () => {
    const draft = await open("halo-menu");
    expect(document.querySelectorAll(".light .on")).toHaveLength(0);
    click(rows()[0]!.querySelector("button[data-value=solid]")!);
    expect(draft.v.map!.lighting!.lights[3]).toEqual({ mode: "solid", brightness: 20 });
    expect(document.querySelectorAll(".light .on")).toHaveLength(3);
  });
  it("lets another layer use the lights of layer 0", async () => {
    const draft = await open();
    expect(q("input[data-role=follow]")).toBeNull();
    layer(1);
    expect(q<HTMLInputElement>("input[data-role=follow]").checked).toBe(false);
    click(q("input[data-role=follow]"));
    await settle();
    expect(draft.v.map!.layers!.find((l) => l.id === 1)!.lighting).toBeUndefined();
    expect(q<HTMLInputElement>("input[data-role=follow]").checked).toBe(true);
  });
  it("applies a preset to the selected layer and marks it", async () => {
    const draft = await open();
    layer(2);
    click(q("[data-preset='Knob only']"));
    const { lights } = draft.v.map!.layers!.find((l) => l.id === 2)!.lighting!;
    expect(lights.map((l) => l.mode)).toEqual(["off", "off", "off", "solid"]);
    expect(q("[data-preset].on").textContent!.trim()).toBe("Knob only");
  });
  it("offers toggle hold only for a control that has one, on any layer", async () => {
    const press = [{ type: 2, code: 0x2c }];
    await open("layer-backlight", true, (map) => {
      map.layers!.find((l) => l.id === 1)!.controls = [
        { index: 1, press, pressBehavior: "toggle" },
      ];
    });
    const option = (row: number) => {
      click(rows()[row]!.querySelector("button[data-value=press]")!);
      return rows()[row]!.querySelector<HTMLButtonElement>("button[data-value=toggleHold]")!;
    };
    expect(option(2).disabled).toBe(false);
    expect(option(3).disabled).toBe(true);
    expect(option(3).title).toBe("Set it to Toggle hold on the Keymap page first");
  });
  it("offers the triggers of a light once it is lit by one", async () => {
    const draft = await open("layer-backlight", true, (map) => {
      map.controls.find((c) => c.index === 1)!.pressBehavior = "toggle";
    });
    const trigger = () => rows()[2]!.querySelector("[data-role=trigger]");
    const light = () => draft.v.map!.lighting!.lights[1];
    expect(trigger()).toBeNull();
    click(rows()[2]!.querySelector("button[data-value=press]")!);
    expect(light()).toEqual({ mode: "press", brightness: 20 });
    expect(rows()[2]!.querySelector("input")).toBeNull();
    click(trigger()!.querySelector("button[data-value=toggleHold]")!);
    expect(light()).toEqual({ mode: "toggleHold", brightness: 20 });
    expect([...rows()[2]!.querySelectorAll(".on")].map((b) => b.textContent!.trim())).toEqual([
      "Trigger on",
      "Toggle hold",
    ]);
    click(rows()[2]!.querySelector("button[data-value=press]")!);
    expect(light()!.mode).toBe("toggleHold");
    expect(unsavedParts(draft.v)).toEqual({ keymap: false, lights: true });
    click(rows()[2]!.querySelector("button[data-value=off]")!);
    expect(trigger()).toBeNull();
  });
  it("offers turning as a trigger for the knob only", async () => {
    const draft = await open();
    const values = (row: number) => {
      click(rows()[row]!.querySelector("button[data-value=press]")!);
      const buttons = rows()[row]!.querySelectorAll<HTMLElement>("[data-role=trigger] button");
      return [...buttons].map((b) => b.dataset.value);
    };
    expect(values(2)).toEqual(["press", "toggleHold"]);
    expect(values(0)).toEqual(["press", "toggleHold", "turn"]);
    click(rows()[0]!.querySelector("button[data-value=turn]")!);
    expect(draft.v.map!.lighting!.lights[3]).toEqual({ mode: "turn", brightness: 20 });
  });
  it("turns the device's lights off and on without touching the keymap", async () => {
    const draft = await open();
    const set = vi.spyOn(api, "setLighting");
    const lights = q<HTMLInputElement>("input[data-role=lights]");
    expect(lights.checked).toBe(true);
    lights.click();
    await settle();
    expect(set.mock.calls[0]![0].mode).toBe(0);
    expect(set.mock.calls[0]![0].lights).toHaveLength(4);
    expect(lights.checked).toBe(false);
    lights.click();
    await settle();
    expect(set.mock.calls[1]![0].mode).toBe(2);
    expect(draft.v.dirty).toBe(false);
  });
  it("goes back and says why when the device does not take the change", async () => {
    await open();
    vi.spyOn(api, "setLighting").mockRejectedValue("The device did not reply in time");
    const lights = q<HTMLInputElement>("input[data-role=lights]");
    lights.click();
    await settle();
    expect(lights.checked).toBe(true);
    expect(q("[role=alert]").textContent).toContain("did not reply in time");
  });
  it("can be edited while the device is not connected", async () => {
    const draft = await open("layer-backlight", false);
    expect(q<HTMLInputElement>("input[data-role=lights]").disabled).toBe(true);
    click(q("[data-preset=Breathe]"));
    expect(draft.v.dirty).toBe(true);
  });
});
