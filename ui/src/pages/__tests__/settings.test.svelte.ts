import { describe, it, expect, afterEach, beforeEach, vi } from "vitest";
import { mount, unmount, flushSync } from "svelte";
import Settings from "../Settings.svelte";
import { setLang } from "../../lib/i18n";
import type { UiSnapshot } from "../../lib/tauri";
import { api } from "../../lib/tauri";
import { resetMocks } from "../../lib/mock";

let app: ReturnType<typeof mount> | undefined;
beforeEach(() => resetMocks());
afterEach(() => {
  if (app) unmount(app);
  app = undefined;
  document.body.innerHTML = "";
  vi.restoreAllMocks();
});
const tick = () => new Promise((r) => setTimeout(r, 0));
const settle = async () => {
  await tick();
  await tick();
  flushSync();
};
const snapshot: UiSnapshot = {
  connected: true,
  online: true,
  battery: [60, 3791, false],
  heartbeats: 12,
  echoes: 11,
  injected: 0,
  lastError: null,
  configPath: "/tmp/keymap.json",
  paused: false,
  standby: false,
  link: true,
  activeLayers: [],
  effectiveLighting: null,
  version: "0.1.0",
};
const q = <T extends Element>(sel: string) => document.querySelector(sel) as T;
const change = (el: HTMLSelectElement, v: string) => {
  el.value = v;
  el.dispatchEvent(new Event("change", { bubbles: true }));
};

describe("Settings page", () => {
  it("shows firmware, lighting, power and general cards from the bridge", async () => {
    setLang("en");
    app = mount(Settings, { target: document.body, props: { snapshot } });
    await settle();
    const text = document.body.textContent ?? "";
    expect(text).toMatch(/Key unit\s*4\.4\.2\s*Receiver\s*4\.4\.2/);
    expect(text).not.toContain("Connection help");
    expect(text).toContain("/tmp/keymap.json");
    expect(q<HTMLSelectElement>("select[data-role=idle]").value).toBe("5");
    expect(q<HTMLSelectElement>("select[data-role=sleep]").value).toBe("3600");
    expect(q<HTMLSelectElement>("select[data-role=standby]").value).toBe("300");
  });
  it("writes global lighting and keeps all three modes available", async () => {
    setLang("en");
    const spy = vi.spyOn(api, "setLighting");
    app = mount(Settings, { target: document.body, props: { snapshot } });
    await settle();
    q<HTMLButtonElement>("[data-role=light-mode] button[data-value='1']").click();
    await settle();
    expect(spy).toHaveBeenCalledTimes(1);
    expect(spy.mock.calls[0]![0].mode).toBe(1);
    expect(spy.mock.calls[0]![0].lights).toHaveLength(4);
    const range = q<HTMLInputElement>("input[data-role=all-on]");
    range.value = "7";
    range.dispatchEvent(new Event("change", { bubbles: true }));
    await settle();
    expect(spy.mock.calls[1]![0].brightness).toBe(7);
    // Off / All on are master switches; only Work lets the layer backlight take effect.
    expect(q<HTMLButtonElement>("[data-role=light-mode] button[data-value='0']").disabled).toBe(
      false,
    );
    expect(q<HTMLButtonElement>("[data-role=light-mode] button[data-value='2']").title).toContain(
      "layer backlight",
    );
  });
  it("writes power and noise settings; the mic state is read-only", async () => {
    setLang("en");
    const sleep = vi.spyOn(api, "setSleepDelay");
    const standby = vi.spyOn(api, "setStandbyDelay");
    const noise = vi.spyOn(api, "setNoiseReduction");
    app = mount(Settings, { target: document.body, props: { snapshot } });
    await settle();
    change(q<HTMLSelectElement>("select[data-role=sleep]"), "7200");
    change(q<HTMLSelectElement>("select[data-role=standby]"), "120");
    await settle();
    expect(sleep).toHaveBeenCalledWith(7200);
    expect(standby).toHaveBeenCalledWith(120);
    const noiseSw = q<HTMLInputElement>("input[data-role=noise]");
    noiseSw.click();
    await settle();
    expect(noise).toHaveBeenCalledWith(0);
    // The microphone card has no "Capture" row: that flag cannot be changed and does not reflect whether recording works.
    expect(document.querySelector("input[data-role=mic]")).toBeNull();
    expect(document.body.textContent).not.toContain("Capture");
  });
  it("sets the system default input and shows the reason when it fails", async () => {
    setLang("en");
    app = mount(Settings, { target: document.body, props: { snapshot } });
    await settle();
    q<HTMLButtonElement>("button[data-role=default-input]").click();
    await settle();
    // A long source name would squash the button: the row shows only the result, and the full name goes in the title.
    expect(document.body.textContent).toContain("Set as the system default input");
    expect(document.body.textContent).not.toContain("AU05");
    expect(q<HTMLElement>("[data-role=audio-source]").title).toContain("AU05");
    vi.spyOn(api, "setDefaultAudioInput").mockRejectedValue("No Vibe Key microphone found");
    q<HTMLButtonElement>("button[data-role=default-input]").click();
    await settle();
    expect(document.body.textContent).toContain("No Vibe Key microphone found");
  });
  it("reads and writes the device's own key table", async () => {
    setLang("en");
    app = mount(Settings, { target: document.body, props: { snapshot } });
    await settle();
    q<HTMLButtonElement>("button[data-role=read-device]").click();
    await settle();
    expect(document.body.textContent).toContain("Top key");
    expect(document.body.textContent).toContain("Enter");
    q<HTMLButtonElement>("button[data-role=write-device]").click();
    await settle();
    expect(document.body.textContent).toContain("Top key: written");
  });
  it("writes halo and close-to-tray settings through the bridge", async () => {
    setLang("en");
    app = mount(Settings, { target: document.body, props: { snapshot } });
    await settle();
    (
      [...document.querySelectorAll("button")].find(
        (b) => b.textContent?.trim() === "Large",
      ) as HTMLButtonElement
    ).click();
    await settle();
    expect((await api.getSettings()).halo.size).toBe("large");
    change(q<HTMLSelectElement>("select[data-role=halo-timeout]"), "10");
    await settle();
    expect((await api.getSettings()).halo.timeoutSeconds).toBe(10);
    q<HTMLButtonElement>("[data-role=close] button[data-value='quit']").click();
    await settle();
    expect((await api.getSettings()).closeToTray).toBe(false);
    q<HTMLButtonElement>("[data-role=close] button[data-value='tray']").click();
    await settle();
    expect((await api.getSettings()).closeToTray).toBe(true);
  });
  it("replaces the keymap file from import / default / device, and guards unsaved edits", async () => {
    setLang("en");
    const replaced: unknown[] = [];
    app = mount(Settings, {
      target: document.body,
      props: { snapshot, onKeymapReplaced: (m: unknown) => replaced.push(m) },
    });
    await settle();
    q<HTMLButtonElement>("button[data-role=load-default]").click();
    await settle();
    expect(replaced).toHaveLength(1);
    expect(document.body.textContent).toContain("Keymap file replaced");
    vi.spyOn(api, "importKeymap").mockResolvedValue(null);
    q<HTMLButtonElement>("button[data-role=import]").click();
    await settle();
    expect(replaced).toHaveLength(1);
    vi.spyOn(api, "importKeymap").mockRejectedValue("The keymap file needs six controls");
    q<HTMLButtonElement>("button[data-role=import]").click();
    await settle();
    expect(replaced).toHaveLength(1);
    expect(document.body.textContent).toContain("six controls");
    vi.spyOn(api, "exportKeymap").mockResolvedValue(null);
    q<HTMLButtonElement>("button[data-role=export]").click();
    await settle();
    expect(document.body.textContent).not.toContain("Exported");
    vi.spyOn(api, "exportKeymap").mockResolvedValue("/home/u/keymap.json");
    q<HTMLButtonElement>("button[data-role=export]").click();
    await settle();
    expect(document.body.textContent).toContain("/home/u/keymap.json");
    unmount(app);
    app = undefined;
    document.body.innerHTML = "";
    app = mount(Settings, { target: document.body, props: { snapshot, dirty: true } });
    await settle();
    expect(q<HTMLButtonElement>("button[data-role=import]").disabled).toBe(true);
    expect(q<HTMLButtonElement>("button[data-role=from-device]").disabled).toBe(true);
    expect(q<HTMLButtonElement>("button[data-role=export]").disabled).toBe(false);
    expect(document.body.textContent).toContain("Save or discard the Keymap page's changes first");
  });
  it("reverts a control when the device write fails, and gates device rows on the connection", async () => {
    setLang("en");
    vi.spyOn(api, "setNoiseReduction").mockRejectedValue("The receiver is not connected");
    vi.spyOn(api, "setSleepDelay").mockRejectedValue("The device did not reply in time");
    app = mount(Settings, { target: document.body, props: { snapshot } });
    await settle();
    const noise = q<HTMLInputElement>("input[data-role=noise]");
    expect(noise.checked).toBe(true);
    noise.click();
    await settle();
    expect(noise.checked).toBe(true);
    expect(document.body.textContent).toContain("The receiver is not connected");
    const sleep = q<HTMLSelectElement>("select[data-role=sleep]");
    change(sleep, "7200");
    await settle();
    expect(sleep.value).toBe("3600");
    expect(document.body.textContent).toContain("did not reply in time");
    unmount(app);
    app = undefined;
    document.body.innerHTML = "";
    app = mount(Settings, {
      target: document.body,
      props: { snapshot: { ...snapshot, connected: false } },
    });
    await settle();
    expect(document.body.textContent).toContain("Connection help");
    expect(q<HTMLInputElement>("input[data-role=noise]").disabled).toBe(true);
    expect(q<HTMLSelectElement>("select[data-role=sleep]").disabled).toBe(true);
    expect(q<HTMLButtonElement>("[data-role=light-mode] button[data-value='1']").disabled).toBe(
      true,
    );
  });
  it("puts a failed autostart write and a failed load on their own rows", async () => {
    setLang("en");
    vi.spyOn(api, "setAutostart").mockRejectedValue("Could not write the autostart entry");
    vi.spyOn(api, "deviceInfo").mockRejectedValue("The receiver did not answer");
    app = mount(Settings, { target: document.body, props: { snapshot } });
    await settle();
    const rowOf = (text: string) =>
      [...document.querySelectorAll(".row")].find((r) => r.textContent?.includes(text));
    expect(rowOf("The receiver did not answer")?.textContent).toContain("Firmware");
    const autostart = q<HTMLInputElement>("input[data-role=autostart]");
    autostart.click();
    await settle();
    expect(autostart.checked).toBe(false);
    expect(rowOf("Could not write the autostart entry")?.textContent).toContain("Launch at login");
  });
  it("shows export results even while the keymap page is dirty", async () => {
    setLang("en");
    vi.spyOn(api, "exportKeymap").mockRejectedValue("Writing /x failed: Permission denied");
    app = mount(Settings, { target: document.body, props: { snapshot, dirty: true } });
    await settle();
    q<HTMLButtonElement>("button[data-role=export]").click();
    await settle();
    expect(document.body.textContent).toContain("Permission denied");
    expect(document.body.textContent).toContain("Save or discard the Keymap page's changes first");
  });
});
