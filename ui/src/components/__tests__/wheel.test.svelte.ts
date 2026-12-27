import { describe, it, expect, afterEach } from "vitest";
import { mount, unmount, flushSync } from "svelte";
import HaloWheel from "../HaloWheel.svelte";
import { setLang } from "../../lib/i18n";

let app: ReturnType<typeof mount> | undefined;
afterEach(() => {
  if (app) unmount(app);
  app = undefined;
  document.body.innerHTML = "";
});
const kb = (c: number) => ({ keyboard: { _0: [{ type: 2, code: c }] } });

describe("halo wheel", () => {
  it("names every option and turns the highlight and the knob to the selection", () => {
    setLang("en");
    const halo = {
      id: "m",
      name: "Main menu",
      options: [
        { label: "One", action: kb(4) },
        { label: "Two", action: kb(5) },
        { label: "Three", action: kb(6) },
      ],
    };
    app = mount(HaloWheel, { target: document.body, props: { halo, selected: 1, size: 360 } });
    flushSync();
    const labels = [...document.querySelectorAll(".label")];
    expect(labels.map((l) => l.textContent)).toEqual(["One", "Two", "Three"]);
    expect(document.querySelector(".label.sel")!.textContent).toBe("Two");
    expect(document.querySelector("path.sel")!.getAttribute("data-index")).toBe("1");
    const dials = [...document.querySelectorAll<SVGGElement>(".dial")];
    expect(dials.map((d) => d.style.transform)).toEqual(["rotate(120deg)", "rotate(120deg)"]);
    expect(document.body.textContent).toContain("Turn to choose");
    const svg = document.querySelector("svg")!;
    expect(svg.getAttribute("width")).toBe("360");
  });
  it("renders nothing without a halo", () => {
    app = mount(HaloWheel, {
      target: document.body,
      props: { halo: null, selected: 0, size: 280 },
    });
    flushSync();
    expect(document.querySelectorAll(".wheel")).toHaveLength(0);
  });
});
