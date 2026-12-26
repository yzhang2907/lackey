import type { Backend, UiEvent, UpdateState } from "./backend";
import { mock } from "./mock";

export type * from "./backend";

export const isTauri = () => typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

async function invoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  const { invoke } = await import("@tauri-apps/api/core");
  return invoke<T>(cmd, args);
}
async function listen<T>(channel: string, handler: (payload: T) => void) {
  const { listen } = await import("@tauri-apps/api/event");
  return listen<T>(channel, (e) => handler(e.payload));
}

const tauri: Backend = {
  api: {
    snapshot: () => invoke("snapshot"),
    getKeymap: () => invoke("get_keymap"),
    validateKeymap: (keymap) => invoke("validate_keymap", { keymap }),
    saveKeymap: (keymap) => invoke("save_keymap", { keymap }),
    deviceInfo: () => invoke("device_info"),
    powerInfo: () => invoke("power_info"),
    setLighting: (lighting) => invoke("set_lighting", { lighting }),
    setSleepDelay: (seconds) => invoke("set_sleep_delay", { seconds }),
    setStandbyDelay: (seconds) => invoke("set_standby_delay", { seconds }),
    setNoiseReduction: (level) => invoke("set_noise_reduction", { level }),
    setDefaultAudioInput: () => invoke("set_default_audio_input"),
    readDeviceKeys: () => invoke("read_device_keys"),
    writeDeviceKeys: () => invoke("write_device_keys"),
    importKeymap: () => invoke("import_keymap"),
    exportKeymap: () => invoke("export_keymap"),
    loadDefaultKeymap: () => invoke("load_default_keymap"),
    keymapFromDevice: () => invoke("keymap_from_device"),
    getSettings: () => invoke("get_settings"),
    setSettings: (patch) => invoke("set_settings", { patch }),
    listWindows: () => invoke("list_windows"),
    getAutostart: () => invoke("get_autostart"),
    setAutostart: (enabled) => invoke("set_autostart", { enabled }),
    updateStatus: () => invoke("update_status"),
    checkUpdate: () => invoke("check_update"),
    installUpdate: () => invoke("install_update"),
    openReleaseNotes: (version) => invoke("open_release_notes", { version }),
  },
  subscribe: (handler) => listen<UiEvent>("lackey", handler),
  subscribeUpdate: (handler) => listen<UpdateState>("lackey-update", handler),
};

// Tauri defines its global before any page script runs, so one check is enough.
export const { api, subscribe, subscribeUpdate } = isTauri() ? tauri : mock;
