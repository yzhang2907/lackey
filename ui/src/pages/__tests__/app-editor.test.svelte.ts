import { describe, it, expect, afterEach, vi } from "vitest";
import { mount, unmount, flushSync } from "svelte";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import Keymap from "../Keymap.svelte";
import { initialDraft, loadSaved, type Draft } from "../../model/draft";
import type { HostKeymap } from "../../model/keymap";
import { setLang } from "../../lib/i18n";
import { api } from "../../lib/tauri";

const load = (): HostKeymap =>
  JSON.parse(readFileSync(resolve(__dirname, "../../../../docs/examples/halo-menu.json"), "utf8"));
let app: ReturnType<typeof mount> | undefined;
afterEach(() => {
  if (app) unmount(app);
  app = undefined;
  document.body.innerHTML = "";
  vi.restoreAllMocks();
});
const buttons = () => [...document.querySelectorAll("button")] as HTMLButtonElement[];
const byText = (t: string) => buttons().find((b) => b.textContent?.trim() === t);
const tick = () => new Promise((r) => setTimeout(r, 0));
const setInput = (el: HTMLInputElement, v: string) => {
  el.value = v;
  el.dispatchEvent(new Event("input", { bubbles: true }));
};

describe("APP editor", () => {
  it("adds an app from the window list and assigns it to the selected gesture", async () => {
    setLang("en");
    const draft = $state<{ v: Draft }>({ v: loadSaved(initialDraft(), load()) });
    app = mount(Keymap, {
      target: document.body,
      props: {
        get draft() {
          return draft.v;
        },
        set draft(d: Draft) {
          draft.v = d;
        },
      },
    });
    flushSync();
    byText("App")!.click();
    flushSync();
    (document.querySelector("[data-role=new-app]") as HTMLButtonElement).click();
    await tick();
    await tick();
    flushSync();
    expect(document.querySelector("[role=dialog]")).toBeTruthy();
    (document.querySelector("button[data-window='google-chrome']") as HTMLButtonElement).click();
    flushSync();
    expect((document.querySelector("input[data-role=app-class]") as HTMLInputElement).value).toBe(
      "google-chrome",
    );
    expect((document.querySelector("input[data-role=app-name]") as HTMLInputElement).value).toBe(
      "Chrome",
    );
    byText("Done")!.click();
    flushSync();
    const lib = draft.v.map!.actionLibrary!;
    expect(lib).toHaveLength(1);
    expect(lib[0]!.slot).toBe(0);
    expect(lib[0]!.action).toEqual({
      application: {
        _0: { bundleIdentifier: "google-chrome", path: "/usr/bin/google-chrome", name: "Chrome" },
      },
    });
    expect(draft.v.map!.controls[0]!.pressAction).toEqual({ library: { _0: lib[0]!.id } });
    expect(document.querySelector("[role=dialog]")).toBeNull();
    expect((document.querySelector(".item .pick") as HTMLElement).title).toBe("google-chrome");
  });
  it("validates and blocks deleting a referenced app", async () => {
    setLang("en");
    const draft = $state<{ v: Draft }>({ v: loadSaved(initialDraft(), load()) });
    app = mount(Keymap, {
      target: document.body,
      props: {
        get draft() {
          return draft.v;
        },
        set draft(d: Draft) {
          draft.v = d;
        },
      },
    });
    flushSync();
    byText("App")!.click();
    flushSync();
    (document.querySelector("[data-role=new-app]") as HTMLButtonElement).click();
    await tick();
    flushSync();
    byText("Done")!.click();
    flushSync();
    expect(document.body.textContent).toContain("Name is required");
    setInput(document.querySelector("input[data-role=app-name]") as HTMLInputElement, "Editor");
    byText("Done")!.click();
    flushSync();
    expect(document.body.textContent).toContain("Fill in WM_CLASS or the path");
    setInput(
      document.querySelector("input[data-role=app-class]") as HTMLInputElement,
      "gnome-text-editor",
    );
    byText("Done")!.click();
    flushSync();
    const id = draft.v.map!.actionLibrary![0]!.id;
    expect(draft.v.map!.controls[0]!.pressAction).toEqual({ library: { _0: id } });
    (document.querySelector(`button[data-edit-app='${id}']`) as HTMLButtonElement).click();
    await tick();
    flushSync();
    byText("Delete")!.click();
    flushSync();
    expect(document.body.textContent).toContain("Top key › Press");
    expect(draft.v.map!.actionLibrary).toHaveLength(1);
  });
  it("rejects item names over 80 characters (Rust NamedHostAction limit)", async () => {
    setLang("en");
    const draft = $state<{ v: Draft }>({ v: loadSaved(initialDraft(), load()) });
    app = mount(Keymap, {
      target: document.body,
      props: {
        get draft() {
          return draft.v;
        },
        set draft(d: Draft) {
          draft.v = d;
        },
      },
    });
    flushSync();
    byText("App")!.click();
    flushSync();
    (document.querySelector("[data-role=new-app]") as HTMLButtonElement).click();
    await tick();
    flushSync();
    setInput(
      document.querySelector("input[data-role=app-name]") as HTMLInputElement,
      "x".repeat(90),
    );
    setInput(document.querySelector("input[data-role=app-class]") as HTMLInputElement, "foo");
    byText("Done")!.click();
    flushSync();
    expect(document.body.textContent).toContain("Name must be 80 characters or fewer");
    expect(draft.v.map!.actionLibrary).toBeUndefined();
  });
  it("shows the window-list reason and still saves a hand-filled app", async () => {
    setLang("en");
    vi.spyOn(api, "listWindows").mockResolvedValue({
      windows: [],
      error: "Wayland session: only XWayland windows can be listed",
    });
    const draft = $state<{ v: Draft }>({ v: loadSaved(initialDraft(), load()) });
    app = mount(Keymap, {
      target: document.body,
      props: {
        get draft() {
          return draft.v;
        },
        set draft(d: Draft) {
          draft.v = d;
        },
      },
    });
    flushSync();
    byText("App")!.click();
    flushSync();
    (document.querySelector("[data-role=new-app]") as HTMLButtonElement).click();
    await tick();
    await tick();
    flushSync();
    expect(document.body.textContent).toContain("Wayland session");
    expect(document.querySelector("button[data-window]")).toBeNull();
    setInput(document.querySelector("input[data-role=app-name]") as HTMLInputElement, "Editor");
    setInput(
      document.querySelector("input[data-role=app-path]") as HTMLInputElement,
      "/usr/bin/gnome-text-editor",
    );
    byText("Done")!.click();
    flushSync();
    expect(draft.v.map!.actionLibrary).toHaveLength(1);
    expect(document.querySelector("[role=dialog]")).toBeNull();
  });
  it("keeps the focus inside the dialog, and closes on Escape without saving", async () => {
    setLang("en");
    const draft = $state<{ v: Draft }>({ v: loadSaved(initialDraft(), load()) });
    app = mount(Keymap, {
      target: document.body,
      props: {
        get draft() {
          return draft.v;
        },
        set draft(d: Draft) {
          draft.v = d;
        },
      },
    });
    flushSync();
    byText("App")!.click();
    flushSync();
    const opener = document.querySelector("[data-role=new-app]") as HTMLButtonElement;
    opener.focus();
    opener.click();
    await tick();
    flushSync();
    const press = (init: KeyboardEventInit) =>
      document.activeElement!.dispatchEvent(
        new KeyboardEvent("keydown", { bubbles: true, cancelable: true, ...init }),
      );
    const name = document.querySelector("input[data-role=app-name]");
    expect(document.activeElement).toBe(name);
    press({ key: "Tab", shiftKey: true });
    expect(document.activeElement).toBe(byText("Done"));
    press({ key: "Tab" });
    expect(document.activeElement).toBe(name);
    press({ key: "Escape", isComposing: true });
    flushSync();
    expect(document.querySelector("[role=dialog]")).toBeTruthy();
    press({ key: "Escape" });
    flushSync();
    expect(document.querySelector("[role=dialog]")).toBeNull();
    expect(document.activeElement).toBe(opener);
    expect(draft.v.dirty).toBe(false);
  });
});
