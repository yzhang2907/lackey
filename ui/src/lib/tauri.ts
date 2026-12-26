import type { Lang } from "./i18n";
import type { HostKeymap, Halo, LayerLighting } from "../model/keymap";
import example from "../../../docs/examples/halo-menu.json";

export type UiSnapshot = {
  connected: boolean;
  online: boolean | null;
  battery: [number | null, number, boolean | null] | null;
  heartbeats: number;
  echoes: number;
  injected: number;
  lastError: string | null;
  configPath: string;
  paused: boolean;
  standby: boolean | null;
  link: boolean | null;
  activeLayers: number[];
  effectiveLighting: LayerLighting | null;
  version: string;
};
export type UiEvent =
  | { kind: "connected" }
  | { kind: "disconnected" }
  | { kind: "key"; control: number; name: string; pressed: boolean; at: number }
  | { kind: "battery"; percent: number | null; millivolts: number; charging: boolean | null }
  | { kind: "haloShow"; halo: Halo; selected: number; size?: number }
  | { kind: "haloSelect"; selected: number }
  | { kind: "haloHide" }
  | { kind: "error"; text: string }
  | { kind: "paused" }
  | { kind: "resumed" }
  | { kind: "stopped" }
  | { kind: "layers"; active: number[] }
  | { kind: "keymapChanged" }
  | { kind: "showUpdates" };
/** Mirrors the JSON of Rust's `UpdateState` one to one (tag = `state`, camelCase). */
export type UpdateState =
  | { state: "unsupported"; reason: "disabled" | "fromSource" | "bundle" }
  | { state: "idle" }
  | { state: "checking" }
  | { state: "upToDate" }
  | { state: "available"; version: string }
  | { state: "downloading"; downloaded: number; total: number | null }
  | { state: "installing" }
  | { state: "error"; message: string };
export type UiLight = {
  kind: number;
  workTime: number;
  breatheLevel: number;
  breatheBrightness: number;
  alwaysOnBrightness: number;
};
export type UiLighting = { mode: number; brightness: number; lights: UiLight[] };
export type UiDeviceInfo = {
  firmware: string | null;
  dongleFirmware: string | null;
  noiseReduction: number[] | null;
  lighting: UiLighting | null;
  errors: string[];
};
export type UiPower = {
  standby: boolean | null;
  standbyDelay: number | null;
  sleepDelay: number | null;
  micEnabled: boolean | null;
  noiseReduction: number | null;
  errors: string[];
};
export type HaloSettings = {
  position: "pointer" | "center";
  timeoutSeconds: number;
  size: "small" | "medium" | "large";
};
export type UpdateSettings = { autoCheck: boolean; notifiedVersion: string | null };
export type AppSettings = {
  idleMinutes: number;
  halo: HaloSettings;
  closeToTray: boolean;
  lang: Lang;
  updates: UpdateSettings;
};
const defaultSettings = (): AppSettings => ({
  idleMinutes: 5,
  halo: { position: "pointer", timeoutSeconds: 4, size: "medium" },
  closeToTray: true,
  lang: "en",
  updates: { autoCheck: true, notifiedVersion: null },
});
let mockSettings: AppSettings = defaultSettings();
let mockUpdate: UpdateState = { state: "idle" };
/** For tests: set the mock's update state. */
export function setMockUpdate(s: UpdateState) {
  mockUpdate = s;
}
const mockUpdateHandlers = new Set<(s: UpdateState) => void>();
/** For tests: number of mock handlers currently registered through `subscribeUpdate`. */
export function mockUpdateHandlerCount(): number {
  return mockUpdateHandlers.size;
}
/** For tests: simulate Rust pushing an update state to every `subscribeUpdate` subscriber. */
export function emitMockUpdate(s: UpdateState) {
  mockUpdate = s;
  for (const h of [...mockUpdateHandlers]) h(s);
}
/** The device's six-entry table: `[index, [[type, code], …]]`. */
export type DeviceKeys = [number, [number, number][]][];
const defaultInfo = (): UiDeviceInfo => ({
  firmware: "4.4.2",
  dongleFirmware: "4.4.2",
  noiseReduction: [1, 64, 6, 232],
  lighting: {
    mode: 2,
    brightness: 14,
    lights: Array.from({ length: 4 }, () => ({
      kind: 0,
      workTime: 10,
      breatheLevel: 3,
      breatheBrightness: 14,
      alwaysOnBrightness: 14,
    })),
  },
  errors: [],
});
let mockInfo: UiDeviceInfo = defaultInfo();
const defaultPower = (): UiPower => ({
  standby: false,
  standbyDelay: 300,
  sleepDelay: 3600,
  micEnabled: false,
  noiseReduction: 1,
  errors: [],
});
let mockPower: UiPower = defaultPower();
const FACTORY: DeviceKeys = [
  [0, [[2, 0x01]]],
  [1, [[2, 0x28]]],
  [2, [[2, 0x29]]],
  [3, [[2, 0x46]]],
  [4, [[2, 0x4f]]],
  [5, [[2, 0x2a]]],
];
// Same as Rust's default_keymap: key 1's factory value 0x01 (invalid code) is written as no action (0) on the host side.
const factoryKeymap = (): HostKeymap => ({
  version: 6,
  controls: FACTORY.map(([index, entries]) => ({
    index,
    press: entries.map(([type, code]) => ({ type, code: code === 0x01 ? 0 : code })),
  })),
  doublePressWindow: 0.3,
  longPressThreshold: 0.5,
});

export const isTauri = () => typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

async function invoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  const { invoke } = await import("@tauri-apps/api/core");
  return invoke<T>(cmd, args);
}

// There is no Tauri in a plain browser (npm run dev / vitest); in-memory data keeps the UI working.
let memory: HostKeymap = JSON.parse(JSON.stringify(example));
/** For tests: reset all in-memory mocks (they are module singletons, so test cases would otherwise affect each other). */
export function resetMocks() {
  memory = JSON.parse(JSON.stringify(example));
  mockActive = [];
  mockSettings = defaultSettings();
  mockInfo = defaultInfo();
  mockPower = defaultPower();
  mockUpdate = { state: "idle" };
  mockUpdateHandlers.clear();
}
let mockActive: number[] = [];
const mockSnapshot = (): UiSnapshot => ({
  connected: true,
  online: true,
  battery: [60, 3791, false],
  heartbeats: 1024,
  echoes: 1024,
  injected: 58,
  lastError: null,
  configPath: "~/.config/lackey/keymap.json",
  paused: false,
  standby: false,
  link: true,
  activeLayers: mockActive,
  effectiveLighting: null,
  version: "0.1.0",
});
function mockValidate(map: HostKeymap): void {
  const idx = new Set(map.controls.map((c) => c.index));
  if (map.controls.length !== 6 || idx.size !== 6)
    throw "The config must contain exactly the six controls, each only once.";
  for (const rec of [map.lighting, ...(map.layers ?? []).map((l) => l.lighting)]) {
    if (!rec) continue;
    if (rec.lights.length !== 4) throw "A backlight entry must cover four lights.";
    if (rec.lights.some((l) => l.brightness < 0 || l.brightness > 20))
      throw "Backlight brightness must be between 0 and 20.";
  }
}

/** One item of `list_windows`: a currently open top-level window (Linux X11). */
export type WindowInfo = { class: string; instance: string; title: string; exe: string };
export type WindowList = { windows: WindowInfo[]; error: string | null };
const MOCK_WINDOWS: WindowInfo[] = [
  {
    class: "google-chrome",
    instance: "google-chrome",
    title: "Chrome",
    exe: "/usr/bin/google-chrome",
  },
  {
    class: "org.gnome.TextEditor",
    instance: "gnome-text-editor",
    title: "Text Editor",
    exe: "/usr/bin/gnome-text-editor",
  },
];

export const api = {
  snapshot: (): Promise<UiSnapshot> =>
    isTauri() ? invoke("snapshot") : Promise.resolve(mockSnapshot()),
  getKeymap: (): Promise<HostKeymap> =>
    isTauri() ? invoke("get_keymap") : Promise.resolve(JSON.parse(JSON.stringify(memory))),
  validateKeymap: async (keymap: HostKeymap): Promise<void> => {
    if (isTauri()) return invoke("validate_keymap", { keymap });
    mockValidate(keymap);
  },
  saveKeymap: async (keymap: HostKeymap): Promise<void> => {
    if (isTauri()) return invoke("save_keymap", { keymap });
    mockValidate(keymap);
    memory = JSON.parse(JSON.stringify(keymap));
  },
  deviceInfo: (): Promise<UiDeviceInfo> =>
    isTauri() ? invoke("device_info") : Promise.resolve(JSON.parse(JSON.stringify(mockInfo))),
  powerInfo: (): Promise<UiPower> =>
    isTauri() ? invoke("power_info") : Promise.resolve(JSON.parse(JSON.stringify(mockPower))),
  setLighting: (lighting: UiLighting): Promise<UiLighting> => {
    if (isTauri()) return invoke("set_lighting", { lighting });
    mockInfo = { ...mockInfo, lighting: JSON.parse(JSON.stringify(lighting)) };
    return Promise.resolve(lighting);
  },
  setSleepDelay: (seconds: number): Promise<number> => {
    if (isTauri()) return invoke("set_sleep_delay", { seconds });
    mockPower.sleepDelay = seconds;
    return Promise.resolve(seconds);
  },
  setStandbyDelay: (seconds: number): Promise<number> => {
    if (isTauri()) return invoke("set_standby_delay", { seconds });
    mockPower.standbyDelay = seconds;
    return Promise.resolve(seconds);
  },
  setNoiseReduction: (level: 0 | 1): Promise<number> => {
    if (isTauri()) return invoke("set_noise_reduction", { level });
    mockPower.noiseReduction = level;
    return Promise.resolve(level);
  },
  setDefaultAudioInput: (): Promise<string> =>
    isTauri()
      ? invoke("set_default_audio_input")
      : Promise.resolve("alsa_input.usb-AU05_mock-00.analog-stereo"),
  readDeviceKeys: (): Promise<DeviceKeys> =>
    isTauri() ? invoke("read_device_keys") : Promise.resolve(JSON.parse(JSON.stringify(FACTORY))),
  writeDeviceKeys: (): Promise<string[]> =>
    isTauri()
      ? invoke("write_device_keys")
      : Promise.resolve(["Top key: written", "Middle key: written"]),
  importKeymap: (): Promise<HostKeymap | null> =>
    isTauri() ? invoke("import_keymap") : Promise.resolve(JSON.parse(JSON.stringify(memory))),
  exportKeymap: (): Promise<string | null> =>
    isTauri() ? invoke("export_keymap") : Promise.resolve("/tmp/keymap.json"),
  loadDefaultKeymap: (): Promise<HostKeymap> => {
    if (isTauri()) return invoke("load_default_keymap");
    memory = factoryKeymap();
    return Promise.resolve(JSON.parse(JSON.stringify(memory)));
  },
  keymapFromDevice: (): Promise<HostKeymap> => {
    if (isTauri()) return invoke("keymap_from_device");
    memory = factoryKeymap();
    return Promise.resolve(JSON.parse(JSON.stringify(memory)));
  },
  getSettings: (): Promise<AppSettings> =>
    isTauri() ? invoke("get_settings") : Promise.resolve(JSON.parse(JSON.stringify(mockSettings))),
  setSettings: (patch: {
    idleMinutes?: number;
    closeToTray?: boolean;
    halo?: Partial<HaloSettings>;
    lang?: Lang;
    updates?: Partial<Pick<UpdateSettings, "autoCheck">>;
  }): Promise<AppSettings> => {
    if (isTauri()) return invoke("set_settings", { patch });
    mockSettings = {
      ...mockSettings,
      ...patch,
      halo: { ...mockSettings.halo, ...(patch.halo ?? {}) },
      updates: { ...mockSettings.updates, ...(patch.updates ?? {}) },
    };
    return Promise.resolve(JSON.parse(JSON.stringify(mockSettings)));
  },
  listWindows: (): Promise<WindowList> =>
    isTauri()
      ? invoke("list_windows")
      : Promise.resolve({ windows: JSON.parse(JSON.stringify(MOCK_WINDOWS)), error: null }),
  getAutostart: (): Promise<boolean> =>
    isTauri() ? invoke("get_autostart") : Promise.resolve(false),
  updateStatus: (): Promise<UpdateState> =>
    isTauri() ? invoke("update_status") : Promise.resolve({ ...mockUpdate }),
  checkUpdate: (): Promise<UpdateState> => {
    if (isTauri()) return invoke("check_update");
    mockUpdate = { state: "upToDate" };
    return Promise.resolve({ ...mockUpdate });
  },
  installUpdate: (): Promise<void> => (isTauri() ? invoke("install_update") : Promise.resolve()),
  openReleaseNotes: (version: string): Promise<void> =>
    isTauri() ? invoke("open_release_notes", { version }) : Promise.resolve(),
  setAutostart: (enabled: boolean): Promise<boolean> =>
    isTauri() ? invoke("set_autostart", { enabled }) : Promise.resolve(enabled),
};

export async function subscribe(handler: (e: UiEvent) => void): Promise<() => void> {
  if (!isTauri()) {
    // Fake events: a right turn every 3 s; Layer 1 held / released every 6 s, so the layer bar's green dot and the light-ring preview can be seen in a browser.
    let tick = 0;
    const timer = setInterval(() => {
      tick += 1;
      handler({
        kind: "key",
        control: 4,
        name: "Turn right",
        pressed: true,
        at: performance.now() / 1000,
      });
      mockActive = tick % 2 === 1 ? [1] : [];
      handler({ kind: "layers", active: mockActive });
      // Wheel: shown for 6 s (the selected item changes), hidden for 3 s, so halo.html can be viewed in a browser.
      if (tick % 3 !== 0 && example.halos?.[0])
        handler({
          kind: "haloShow",
          halo: example.halos[0] as Halo,
          selected: tick % 7,
          size: 360,
        });
      else handler({ kind: "haloHide" });
    }, 3000);
    return () => clearInterval(timer);
  }
  const { listen } = await import("@tauri-apps/api/event");
  return listen<UiEvent>("lackey", (ev) => handler(ev.payload));
}

/** Subscribe to update states pushed by Rust (the `lackey-update` channel); in a browser only the mock pushes events. */
export async function subscribeUpdate(handler: (s: UpdateState) => void): Promise<() => void> {
  if (!isTauri()) {
    mockUpdateHandlers.add(handler);
    return () => {
      mockUpdateHandlers.delete(handler);
    };
  }
  const { listen } = await import("@tauri-apps/api/event");
  return listen<UpdateState>("lackey-update", (ev) => handler(ev.payload));
}
