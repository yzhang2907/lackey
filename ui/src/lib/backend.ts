import type { Lang } from "./i18n";
import type { HostKeymap, Halo, LayerLighting } from "../model/keymap";

// The commands and events of apps/lackey, as the UI sees them. lib/tauri.ts
// calls the app; lib/mock.ts keeps the data in memory.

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
  showWindowOnStart: boolean;
  closeToTray: boolean;
  lang: Lang;
  updates: UpdateSettings;
};
/** The device's six-entry table: `[index, [[type, code], …]]`. */
export type DeviceKeys = [number, [number, number][]][];
/** One item of `list_windows`: a currently open top-level window (Linux X11). */
export type WindowInfo = { class: string; instance: string; title: string; exe: string };
export type WindowList = { windows: WindowInfo[]; error: string | null };
export type SettingsPatch = {
  idleMinutes?: number;
  showWindowOnStart?: boolean;
  closeToTray?: boolean;
  halo?: Partial<HaloSettings>;
  lang?: Lang;
  updates?: Partial<Pick<UpdateSettings, "autoCheck">>;
};

export type Api = {
  snapshot(): Promise<UiSnapshot>;
  getKeymap(): Promise<HostKeymap>;
  validateKeymap(keymap: HostKeymap): Promise<void>;
  saveKeymap(keymap: HostKeymap): Promise<void>;
  deviceInfo(): Promise<UiDeviceInfo>;
  powerInfo(): Promise<UiPower>;
  setLighting(lighting: UiLighting): Promise<UiLighting>;
  setSleepDelay(seconds: number): Promise<number>;
  setStandbyDelay(seconds: number): Promise<number>;
  setNoiseReduction(level: 0 | 1): Promise<number>;
  setDefaultAudioInput(): Promise<string>;
  readDeviceKeys(): Promise<DeviceKeys>;
  writeDeviceKeys(): Promise<string[]>;
  /** null: the file dialog was cancelled. */
  importKeymap(): Promise<HostKeymap | null>;
  exportKeymap(): Promise<string | null>;
  loadDefaultKeymap(): Promise<HostKeymap>;
  keymapFromDevice(): Promise<HostKeymap>;
  getSettings(): Promise<AppSettings>;
  setSettings(patch: SettingsPatch): Promise<AppSettings>;
  listWindows(): Promise<WindowList>;
  getAutostart(): Promise<boolean>;
  setAutostart(enabled: boolean): Promise<boolean>;
  updateStatus(): Promise<UpdateState>;
  checkUpdate(): Promise<UpdateState>;
  installUpdate(): Promise<void>;
  openReleaseNotes(version: string): Promise<void>;
};

export type Unsubscribe = () => void;
export type Backend = {
  api: Api;
  subscribe(handler: (e: UiEvent) => void): Promise<Unsubscribe>;
  /** Update states have their own channel. */
  subscribeUpdate(handler: (s: UpdateState) => void): Promise<Unsubscribe>;
};
