import { describe, it, expect, afterEach, vi } from "vitest";
import { mount, unmount, flushSync } from "svelte";
import type { UiEvent } from "../lib/tauri";
import type { HostKeymap } from "../model/keymap";

// Capture the event callback App subscribes with, so tests can emit keymapChanged by hand.
let emit: ((e: UiEvent) => void) | undefined;
vi.mock("../lib/tauri", async (importOriginal) => {
  const mod = await importOriginal<typeof import("../lib/tauri")>();
  return {
    ...mod,
    subscribe: async (h: (e: UiEvent) => void) => {
      emit = h;
      return () => {};
    },
  };
});
const { api } = await import("../lib/tauri");
const { default: App } = await import("../App.svelte");
const { setLang } = await import("../lib/i18n");

let app: ReturnType<typeof mount> | undefined;
afterEach(() => {
  if (app) unmount(app);
  app = undefined;
  emit = undefined;
  document.body.innerHTML = "";
  vi.restoreAllMocks();
});
const settle = async () => {
  for (let i = 0; i < 3; i++) await new Promise((r) => setTimeout(r, 0));
  flushSync();
};
/** A keymap whose six controls all have the same keycode. */
const keymap = (code: number): HostKeymap => ({
  version: 6,
  controls: [0, 1, 2, 3, 4, 5].map((index) => ({ index, press: [{ type: 2, code }] })),
  doublePressWindow: 0.3,
  longPressThreshold: 0.5,
});
const F1 = 0x3a,
  F2 = 0x3b,
  F3 = 0x3c;
const cards = () => [...document.querySelectorAll(".cards")].map((e) => e.textContent).join("");
const button = (text: string) =>
  [...document.querySelectorAll("button")].find(
    (b) => b.textContent?.trim() === text,
  ) as HTMLButtonElement;

describe("App keymapChanged event", () => {
  it("reloads the keymap when there are no unsaved edits", async () => {
    setLang("en");
    const spy = vi.spyOn(api, "getKeymap").mockResolvedValue(keymap(F1));
    app = mount(App, { target: document.body });
    await settle();
    expect(cards()).toContain("F1");
    spy.mockResolvedValue(keymap(F2));
    emit?.({ kind: "keymapChanged" });
    await settle();
    expect(cards()).toContain("F2");
    expect(cards()).not.toContain("F1");
  });

  it("keeps unsaved edits and only updates what revert goes back to", async () => {
    setLang("en");
    const spy = vi.spyOn(api, "getKeymap").mockResolvedValue(keymap(F1));
    app = mount(App, { target: document.body });
    await settle();
    button("Enter").click();
    flushSync();
    expect(cards()).toContain("Enter");
    spy.mockResolvedValue(keymap(F2));
    emit?.({ kind: "keymapChanged" });
    await settle();
    expect(cards()).toContain("Enter");
    expect(cards()).toContain("F1");
    button("Discard changes").click();
    flushSync();
    expect(cards()).toContain("F2");
    expect(cards()).not.toContain("Enter");
  });

  it("ignores an older keymap response that resolves after a newer one", async () => {
    setLang("en");
    const spy = vi.spyOn(api, "getKeymap").mockResolvedValue(keymap(F1));
    app = mount(App, { target: document.body });
    await settle();
    const pending: ((m: HostKeymap) => void)[] = [];
    spy.mockImplementation(
      () =>
        new Promise((r) => {
          pending.push(r);
        }),
    );
    emit?.({ kind: "keymapChanged" });
    emit?.({ kind: "keymapChanged" });
    pending[1]!(keymap(F2));
    pending[0]!(keymap(F3));
    await settle();
    expect(cards()).toContain("F2");
    expect(cards()).not.toContain("F3");
  });
});
