import { describe, it, expect, afterEach, vi } from "vitest";
import { mount, unmount, flushSync } from "svelte";
import type { UiEvent, UiSnapshot } from "../lib/tauri";

// Capture the event callback App subscribes with, so tests can emit error events by hand.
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
  vi.useRealTimers();
  if (app) unmount(app);
  app = undefined;
  emit = undefined;
  document.body.innerHTML = "";
  vi.restoreAllMocks();
});
const tick = () => new Promise((r) => setTimeout(r, 0));
const snap = (lastError: string | null): UiSnapshot => ({
  connected: false,
  online: null,
  battery: null,
  heartbeats: 0,
  echoes: 0,
  injected: 0,
  lastError,
  configPath: "x",
  paused: false,
  standby: null,
  link: null,
  activeLayers: [],
  effectiveLighting: null,
  version: "0.1.0",
});
const bar = () => document.querySelector('[data-role="backend-error"]')?.textContent ?? null;

describe("App backend error bar", () => {
  it("keeps an error event that arrives while an older snapshot request is in flight", async () => {
    setLang("en");
    let resolve: ((s: UiSnapshot) => void) | undefined;
    vi.spyOn(api, "snapshot").mockImplementation(
      () =>
        new Promise((r) => {
          resolve = r;
        }),
    );
    app = mount(App, { target: document.body });
    await tick();
    // An error event arrives before the first snapshot returns: shown at once.
    emit?.({ kind: "error", text: "new error" });
    flushSync();
    expect(bar()).toContain("new error");
    // A request sent before the event returns late with old state: it must not overwrite the event.
    resolve?.(snap("old error"));
    await tick();
    flushSync();
    expect(bar()).toContain("new error");
  });

  it("lets a snapshot requested after the event clear the error", async () => {
    setLang("en");
    const spy = vi.spyOn(api, "snapshot").mockResolvedValue(snap(null));
    // Fake only setInterval (the 2 s poll); the setTimeout used by tick stays real.
    vi.useFakeTimers({ toFake: ["setInterval", "clearInterval"] });
    app = mount(App, { target: document.body });
    await tick();
    await tick();
    emit?.({ kind: "error", text: "injector" });
    flushSync();
    expect(bar()).toContain("injector");
    // After the backend recovers, the next snapshot has no error: the message disappears.
    vi.advanceTimersByTime(2000);
    await tick();
    flushSync();
    expect(spy).toHaveBeenCalledTimes(2);
    expect(bar()).toBeNull();
  });

  it("ignores an older snapshot that resolves after a newer one", async () => {
    setLang("en");
    const pending: ((s: UiSnapshot) => void)[] = [];
    vi.spyOn(api, "snapshot").mockImplementation(
      () =>
        new Promise((r) => {
          pending.push(r);
        }),
    );
    vi.useFakeTimers({ toFake: ["setInterval", "clearInterval"] });
    app = mount(App, { target: document.body });
    await tick();
    vi.advanceTimersByTime(2000);
    await tick();
    expect(pending.length).toBe(2);
    // The newer request returns first: the backend no longer has an error.
    pending[1]!(snap(null));
    await tick();
    flushSync();
    expect(bar()).toBeNull();
    // The old request returns late with the old error: dropped.
    pending[0]!(snap("old error"));
    await tick();
    flushSync();
    expect(bar()).toBeNull();
  });
});
