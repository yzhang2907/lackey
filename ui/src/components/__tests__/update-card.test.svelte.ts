import { describe, it, expect, afterEach, beforeEach, vi } from "vitest";
import { mount, unmount, flushSync } from "svelte";
import UpdateCard from "../UpdateCard.svelte";
import { api } from "../../lib/tauri";
import { resetMocks, setMockUpdate, emitMockUpdate, mockUpdateHandlerCount } from "../../lib/mock";
import { setLang } from "../../lib/i18n";

let app: ReturnType<typeof mount> | undefined;
beforeEach(() => {
  setLang("en");
  resetMocks();
});
afterEach(() => {
  vi.restoreAllMocks();
  if (app) unmount(app);
  app = undefined;
  document.body.innerHTML = "";
});

/** Mount and wait for the async loads (state, settings, version) to settle. */
async function render() {
  app = mount(UpdateCard, { target: document.body });
  await new Promise((r) => setTimeout(r, 0));
  flushSync();
}
const button = (name: string) =>
  [...document.querySelectorAll("button")].find((b) => b.textContent?.trim() === name) as
    HTMLButtonElement | undefined;
const click = (el: Element) => {
  (el as HTMLElement).click();
  flushSync();
};
const text = () => document.body.textContent ?? "";

describe("update card", () => {
  it("shows the version and installs on click", async () => {
    setMockUpdate({ state: "available", version: "0.2.0" });
    const install = vi.spyOn(api, "installUpdate");
    await render();
    expect(text()).toMatch(/0\.2\.0/);
    click(button("Download and install")!);
    expect(install).toHaveBeenCalledOnce();
  });
  it("disables install while downloading and shows progress", async () => {
    setMockUpdate({ state: "downloading", downloaded: 1048576, total: 4194304 });
    await render();
    expect(button("Download and install")).toBeUndefined();
    expect(button("Check for updates")!.disabled).toBe(true);
    expect(text()).toMatch(/1\.0 \/ 4\.0 MB/);
  });
  it("explains source runs", async () => {
    setMockUpdate({ state: "unsupported", reason: "fromSource" });
    await render();
    expect(text()).toContain("Running from source; updates are not automatic");
  });
  it("shows only a note when updates are turned off", async () => {
    setMockUpdate({ state: "unsupported", reason: "disabled" });
    await render();
    expect(text()).toContain("Lackey does not look for updates yet");
    expect(button("Check for updates")).toBeUndefined();
    expect(document.querySelector("input[type=checkbox]")).toBeNull();
  });
  it("explains unsupported bundles", async () => {
    setMockUpdate({ state: "unsupported", reason: "bundle" });
    await render();
    expect(text()).toContain("Automatic updates are not supported for this install type");
  });
  it("auto-check toggle writes settings", async () => {
    const spy = vi.spyOn(api, "setSettings");
    await render();
    const box = document.querySelector(
      'input[type=checkbox][aria-label="Check for updates automatically"]',
    ) as HTMLInputElement;
    expect(box.checked).toBe(true);
    click(box);
    expect(spy).toHaveBeenCalledWith({ updates: { autoCheck: false } });
  });
  it("release notes link opens the release page", async () => {
    setMockUpdate({ state: "available", version: "0.2.0" });
    const open = vi.spyOn(api, "openReleaseNotes");
    await render();
    click(button("Release notes")!);
    expect(open).toHaveBeenCalledWith("0.2.0");
  });
  it("progress without a total shows only the downloaded size", async () => {
    setMockUpdate({ state: "downloading", downloaded: 2097152, total: null });
    await render();
    expect(text()).toMatch(/2\.0 MB/);
    expect(text()).not.toContain("NaN");
    expect(text()).not.toContain(" / ");
  });
  it("renders the remaining states", async () => {
    const cases: [Parameters<typeof setMockUpdate>[0], string][] = [
      [
        { state: "error", message: "Download failed: network unreachable" },
        "Download failed: network unreachable",
      ],
      [{ state: "upToDate" }, "You're up to date"],
      [{ state: "checking" }, "Checking…"],
      [{ state: "installing" }, "Installing…"],
    ];
    for (const [s, expected] of cases) {
      setMockUpdate(s);
      await render();
      expect(text()).toContain(expected);
      if (s.state === "checking" || s.state === "installing")
        expect(button("Check for updates")!.disabled).toBe(true);
      else expect(button("Check for updates")!.disabled).toBe(false);
      unmount(app!);
      app = undefined;
      document.body.innerHTML = "";
    }
  });
  it("check button asks Rust and shows the result", async () => {
    const check = vi.spyOn(api, "checkUpdate");
    await render();
    click(button("Check for updates")!);
    await new Promise((r) => setTimeout(r, 0));
    flushSync();
    expect(check).toHaveBeenCalledOnce();
    expect(text()).toContain("You're up to date");
  });
  it("auto-check toggle rolls the checkbox back and shows the error when saving fails", async () => {
    vi.spyOn(api, "setSettings").mockRejectedValueOnce("boom");
    await render();
    const box = document.querySelector(
      'input[type=checkbox][aria-label="Check for updates automatically"]',
    ) as HTMLInputElement;
    click(box);
    await new Promise((r) => setTimeout(r, 0));
    flushSync();
    expect(box.checked).toBe(true);
    expect(text()).toContain("boom");
  });
  it("follows pushed states (progress, then installing)", async () => {
    await render();
    emitMockUpdate({ state: "downloading", downloaded: 1048576, total: 4194304 });
    flushSync();
    expect(text()).toMatch(/1\.0 \/ 4\.0 MB/);
    emitMockUpdate({ state: "installing" });
    flushSync();
    expect(text()).toContain("Installing…");
    expect(text()).not.toMatch(/4\.0 MB/);
  });
  it("a push arriving before updateStatus resolves is not overwritten by it", async () => {
    let resolve!: (s: Awaited<ReturnType<typeof api.updateStatus>>) => void;
    vi.spyOn(api, "updateStatus").mockReturnValueOnce(
      new Promise((r) => {
        resolve = r;
      }),
    );
    app = mount(UpdateCard, { target: document.body });
    await new Promise((r) => setTimeout(r, 0)); // wait for the subscription to register
    emitMockUpdate({ state: "installing" });
    resolve({ state: "idle" });
    await new Promise((r) => setTimeout(r, 0));
    flushSync();
    expect(text()).toContain("Installing…");
  });
  it("unsubscribes on unmount", async () => {
    await render();
    expect(mockUpdateHandlerCount()).toBe(1);
    unmount(app!);
    app = undefined;
    expect(mockUpdateHandlerCount()).toBe(0);
  });
  it("unsubscribes when unmounted before subscribeUpdate resolves", async () => {
    app = mount(UpdateCard, { target: document.body });
    unmount(app);
    app = undefined; // the subscription promise has not settled yet
    await new Promise((r) => setTimeout(r, 0));
    expect(mockUpdateHandlerCount()).toBe(0);
  });
  it("disables the install button as soon as it is clicked, so a double click installs once", async () => {
    setMockUpdate({ state: "available", version: "0.2.0" });
    // The call never finishes (a real download takes a while), and Rust has not pushed the download state yet
    const install = vi.spyOn(api, "installUpdate").mockReturnValue(new Promise(() => {}));
    await render();
    const btn = button("Download and install")!;
    click(btn);
    expect(btn.disabled).toBe(true);
    expect(button("Check for updates")!.disabled).toBe(true);
    click(btn);
    expect(install).toHaveBeenCalledOnce();
  });
  it("an install failure shows the error once and the install button comes back", async () => {
    setMockUpdate({ state: "available", version: "0.2.0" });
    let reject!: (e: unknown) => void;
    const install = vi.spyOn(api, "installUpdate").mockReturnValueOnce(
      new Promise((_, r) => {
        reject = r;
      }),
    );
    await render();
    click(button("Download and install")!);
    // Rust: downloading; on failure it puts the state back to "New version available", then ends the call with an error
    emitMockUpdate({ state: "downloading", downloaded: 1048576, total: 4194304 });
    flushSync();
    expect(button("Download and install")).toBeUndefined();
    emitMockUpdate({ state: "available", version: "0.2.0" });
    reject("Authorization cancelled; you can try again later");
    await new Promise((r) => setTimeout(r, 0));
    flushSync();
    expect(text().split("Authorization cancelled; you can try again later").length - 1).toBe(1);
    expect(text()).toContain("New version available");
    const again = button("Download and install")!;
    expect(again.disabled).toBe(false);
    expect(button("Check for updates")!.disabled).toBe(false);
    // Clicking again retries directly, without checking first
    click(again);
    expect(install).toHaveBeenCalledTimes(2);
  });
  it("shows the error row when checkUpdate rejects", async () => {
    vi.spyOn(api, "checkUpdate").mockRejectedValueOnce("network down");
    await render();
    click(button("Check for updates")!);
    await new Promise((r) => setTimeout(r, 0));
    flushSync();
    expect(text()).toContain("network down");
  });
});
