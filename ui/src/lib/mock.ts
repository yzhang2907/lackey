import example from "../../../docs/examples/halo-menu.json";
import type { Halo, HostKeymap } from "../model/keymap";
import type {
  AppSettings,
  Backend,
  DeviceKeys,
  UiDeviceInfo,
  UiPower,
  UiSnapshot,
  UpdateState,
  WindowInfo,
} from "./backend";
import { clone } from "./clone";

// In-memory backend for a plain browser (npm run dev) and the tests.

const defaultSettings = (): AppSettings => ({
  idleMinutes: 5,
  halo: { position: "pointer", timeoutSeconds: 4, size: "medium" },
  showWindowOnStart: true,
  closeToTray: true,
  lang: "en",
  updates: { autoCheck: true, notifiedVersion: null },
});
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
const defaultPower = (): UiPower => ({
  standby: false,
  standbyDelay: 300,
  sleepDelay: 3600,
  micEnabled: false,
  noiseReduction: 1,
  errors: [],
});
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

function validate(map: HostKeymap): void {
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

const initial = () => ({
  keymap: clone(example) as HostKeymap,
  activeLayers: [] as number[],
  settings: defaultSettings(),
  info: defaultInfo(),
  power: defaultPower(),
  update: { state: "idle" } as UpdateState,
});
let state = initial();
const updateHandlers = new Set<(s: UpdateState) => void>();

/** Reset everything: the state is shared by the whole module, so test cases would otherwise affect each other. */
export function resetMocks() {
  state = initial();
  updateHandlers.clear();
}
export function setMockUpdate(s: UpdateState) {
  state.update = s;
}
/** Simulate Rust pushing an update state to every `subscribeUpdate` subscriber. */
export function emitMockUpdate(s: UpdateState) {
  state.update = s;
  for (const h of [...updateHandlers]) h(s);
}
export const mockUpdateHandlerCount = () => updateHandlers.size;

const snapshot = (): UiSnapshot => ({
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
  activeLayers: state.activeLayers,
  effectiveLighting: null,
  version: "0.1.0",
});

export const mock: Backend = {
  api: {
    snapshot: async () => snapshot(),
    getKeymap: async () => clone(state.keymap),
    validateKeymap: async (keymap) => validate(keymap),
    saveKeymap: async (keymap) => {
      validate(keymap);
      state.keymap = clone(keymap);
    },
    deviceInfo: async () => clone(state.info),
    powerInfo: async () => clone(state.power),
    setLighting: async (lighting) => {
      state.info.lighting = clone(lighting);
      return lighting;
    },
    setSleepDelay: async (seconds) => (state.power.sleepDelay = seconds),
    setStandbyDelay: async (seconds) => (state.power.standbyDelay = seconds),
    setNoiseReduction: async (level) => (state.power.noiseReduction = level),
    setDefaultAudioInput: async () => "alsa_input.usb-AU05_mock-00.analog-stereo",
    readDeviceKeys: async () => clone(FACTORY),
    writeDeviceKeys: async () => ["Top key: copied", "Middle key: copied"],
    importKeymap: async () => clone(state.keymap),
    exportKeymap: async () => "/tmp/keymap.json",
    loadDefaultKeymap: async () => clone((state.keymap = factoryKeymap())),
    keymapFromDevice: async () => clone((state.keymap = factoryKeymap())),
    getSettings: async () => clone(state.settings),
    setSettings: async (patch) => {
      const s = state.settings;
      state.settings = {
        ...s,
        ...patch,
        halo: { ...s.halo, ...patch.halo },
        updates: { ...s.updates, ...patch.updates },
      };
      return clone(state.settings);
    },
    listWindows: async () => ({ windows: clone(MOCK_WINDOWS), error: null }),
    getAutostart: async () => false,
    setAutostart: async (enabled) => enabled,
    updateStatus: async () => ({ ...state.update }),
    checkUpdate: async () => ({ ...(state.update = { state: "upToDate" }) }),
    installUpdate: async () => {},
    openReleaseNotes: async () => {},
  },
  subscribe: async (handler) => {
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
      state.activeLayers = tick % 2 === 1 ? [1] : [];
      handler({ kind: "layers", active: state.activeLayers });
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
  },
  subscribeUpdate: async (handler) => {
    updateHandlers.add(handler);
    return () => {
      updateHandlers.delete(handler);
    };
  },
};
