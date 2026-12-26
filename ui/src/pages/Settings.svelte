<script lang="ts">
  import { onMount } from "svelte";
  import { t, lang, setLang, colon, LANGS, LANG_NAMES, type Key } from "../lib/i18n";
  import {
    api,
    type UiSnapshot,
    type UiDeviceInfo,
    type UiPower,
    type HaloSettings,
    type UiLighting,
    type DeviceKeys,
  } from "../lib/tauri";
  import Icon from "../components/Icon.svelte";
  import Segmented from "../components/Segmented.svelte";
  import Select from "../components/Select.svelte";
  import SettingRow from "../components/SettingRow.svelte";
  import Switch from "../components/Switch.svelte";
  import UpdateCard from "../components/UpdateCard.svelte";
  import { getTheme, setTheme, type Theme } from "../lib/theme";
  import { entriesLabel, CONTROL_NAMES } from "../model/labels";
  import type { HostKeymap } from "../model/keymap";

  /** Settings page: every change is written to the device / settings file at once and read back; failures show in red at the right of the row (§6 / §9); there is no save button. */
  let {
    snapshot,
    dirty = false,
    onKeymapReplaced,
  }: {
    snapshot: UiSnapshot | null;
    dirty?: boolean;
    onKeymapReplaced?: (map: HostKeymap) => void;
  } = $props();
  let info = $state<UiDeviceInfo | null>(null);
  let power = $state<UiPower | null>(null);
  let idle = $state(5);
  let autostart = $state(false);
  let closeToTray = $state(true);
  let halo = $state<HaloSettings>({ position: "pointer", timeoutSeconds: 4, size: "medium" });
  let theme = $state<Theme>(getTheme());
  /** One error per row (key = row name). */
  let rowError = $state<Record<string, string>>({});
  let audioSource = $state("");
  let deviceKeys = $state<DeviceKeys | null>(null);
  let writeReport = $state<string[]>([]);
  // Translated once: App creates the page again when the language changes.
  const labels = <V,>(options: [V, Key][]) =>
    options.map(([value, name]) => ({ value, label: t(name) }));
  const THEMES = labels<Theme>([
    ["system", "System"],
    ["dark", "Dark"],
    ["light", "Light"],
  ]);
  const SIZES = labels<HaloSettings["size"]>([
    ["small", "Small"],
    ["medium", "Medium"],
    ["large", "Large"],
  ]);
  const POSITIONS = labels<HaloSettings["position"]>([
    ["pointer", "Around the pointer"],
    ["center", "Screen centre"],
  ]);
  const CLOSE = labels<"tray" | "quit">([
    ["tray", "Stay in tray"],
    ["quit", "Quit"],
  ]);
  const LIGHT_MODES = [
    ...labels<number>([
      [0, "Off (all lights)"],
      [1, "All on"],
    ]),
    { value: 2, label: t("Work"), title: t("Uses the layer backlight set on the Keymap page") },
  ];
  const minutes = (n: number) => (n === 0 ? t("Never") : `${n} ${t("min")}`);
  const IDLE = [0, 1, 5, 10, 15, 30, 60].map((m) => ({ value: m, label: minutes(m) }));
  const SLEEP = [0, 3600, 7200, 10800, 14400].map((s) => ({
    value: s,
    label: s === 0 ? t("Never") : `${s / 3600} ${t("h")}`,
  }));
  const STANDBY = [60, 120, 300, 600, 1800].map((s) => ({ value: s, label: minutes(s / 60) }));
  const HALO_TIMEOUT = [2, 4, 6, 10].map((s) => ({ value: s, label: `${s} ${t("s")}` }));
  const LANGUAGES = LANGS.map((l) => ({ value: l, label: LANG_NAMES[l] }));

  /** Each part loads by itself, and a failure shows on the row it belongs to. */
  const load = () =>
    Promise.all([
      write(
        "device",
        () => Promise.all([api.deviceInfo(), api.powerInfo()]),
        ([i, p]) => {
          info = i;
          power = p;
        },
      ),
      write("idle", api.getSettings, (s) => {
        idle = s.idleMinutes;
        halo = s.halo;
        closeToTray = s.closeToTray;
      }),
      write("autostart", api.getAutostart, (on) => {
        autostart = on;
      }),
    ]);
  onMount(load);

  /** Rows being written: their controls are disabled during the write, so repeated writes do not queue up within the 15 s timeout window. */
  let busy = $state<Record<string, boolean>>({});
  /** Run one read or write for a row: on success clear the row's error and pass the result to apply; on failure put the error on the row and leave the state alone, so the control goes back to its last value. */
  async function write<T>(row: string, run: () => Promise<T>, apply: (v: T) => void) {
    busy[row] = true;
    try {
      apply(await run());
      rowError[row] = "";
    } catch (e) {
      rowError[row] = String(e);
    } finally {
      busy[row] = false;
    }
  }
  const online = $derived(!!snapshot?.connected);
  // Global lighting: the four light records are sent back as they are, only mode / brightness change (Rust requires all four).
  const setLightingGlobal = (patch: Partial<Pick<UiLighting, "mode" | "brightness">>) => {
    if (!info?.lighting) return;
    const desired = { ...info.lighting, ...patch };
    return write(
      "lighting",
      () => api.setLighting(desired),
      (l) => {
        if (info) info = { ...info, lighting: l };
      },
    );
  };
  const setSleep = (seconds: number) =>
    write(
      "sleep",
      () => api.setSleepDelay(seconds),
      (v) => {
        if (power) power.sleepDelay = v;
      },
    );
  const setStandby = (seconds: number) =>
    write(
      "standby",
      () => api.setStandbyDelay(seconds),
      (v) => {
        if (power) power.standbyDelay = v;
      },
    );
  // There is no "Capture" row: the `2a` flag cannot be changed and does not reflect whether the microphone can record (tested 2026-10-20), see docs/02 §8.
  const setNoise = (on: boolean) =>
    write(
      "noise",
      () => api.setNoiseReduction(on ? 1 : 0),
      (v) => {
        if (power) power.noiseReduction = v;
      },
    );
  const setDefaultInput = () =>
    write(
      "audio",
      () => api.setDefaultAudioInput(),
      (name) => {
        audioSource = name;
      },
    );
  const readDevice = () =>
    write(
      "deviceKeys",
      () => api.readDeviceKeys(),
      (k) => {
        deviceKeys = k;
        writeReport = [];
      },
    );
  const writeDevice = () =>
    write(
      "deviceKeys",
      () => api.writeDeviceKeys(),
      (r) => {
        writeReport = r;
        deviceKeys = null;
      },
    );
  const setIdle = (idleMinutes: number) =>
    write(
      "idle",
      () => api.setSettings({ idleMinutes }),
      (s) => {
        idle = s.idleMinutes;
      },
    );
  const setHalo = (patch: Partial<HaloSettings>) =>
    write(
      "halo",
      () => api.setSettings({ halo: patch }),
      (s) => {
        halo = s.halo;
      },
    );
  const setClose = (tray: boolean) =>
    write(
      "close",
      () => api.setSettings({ closeToTray: tray }),
      (s) => {
        closeToTray = s.closeToTray;
      },
    );
  const setAutostart = (on: boolean) =>
    write(
      "autostart",
      () => api.setAutostart(on),
      (v) => {
        autostart = v;
      },
    );
  // Keymap file card: the three actions that replace the keymap file share one flow; cancelling (null) shows no message.
  let fileNote = $state("");
  let fileError = $state("");
  async function replaceWith(run: () => Promise<HostKeymap | null>) {
    fileNote = "";
    fileError = "";
    try {
      const map = await run();
      if (!map) return;
      onKeymapReplaced?.(map);
      fileNote = t("Keymap file replaced");
    } catch (e) {
      fileError = String(e);
    }
  }
  async function exportFile() {
    fileNote = "";
    fileError = "";
    try {
      const p = await api.exportKeymap();
      if (p) fileNote = t("Exported to {path}", { path: p });
    } catch (e) {
      fileError = String(e);
    }
  }
</script>

<div class="page">
  <section class="card">
    <h3>
      {t("Vibe Key")}
      <span class="r"><button class="outline" onclick={load}>{t("Refresh")}</button></span>
    </h3>
    <SettingRow label={t("Firmware")} error={rowError.device}>
      <span class="muted">{t("Key unit")}</span><span class="mono">{info?.firmware ?? "—"}</span>
      <span class="muted">{t("Receiver")}</span><span class="mono">
        {info?.dongleFirmware ?? "—"}
      </span>
    </SettingRow>
    <SettingRow
      label={t("Idle timeout")}
      title={t("After this long without input, the device uses its own keys")}
      error={rowError.idle}
    >
      <Select
        role="idle"
        label={t("Idle timeout")}
        options={IDLE}
        value={idle}
        onChange={setIdle}
      />
    </SettingRow>
    <SettingRow label={t("Device key table")} error={rowError.deviceKeys}>
      <button class="outline" data-role="write-device" disabled={!online} onclick={writeDevice}>
        {t("Write to device")}
      </button>
      <button class="outline" data-role="read-device" disabled={!online} onclick={readDevice}>
        {t("Read from device")}
      </button>
    </SettingRow>
    {#if deviceKeys}
      <ul class="keys">
        {#each deviceKeys as [index, entries]}<li>
            <span class="k">{t(CONTROL_NAMES[index] ?? "")}</span><span class="mono">
              {entriesLabel(entries.map(([type, code]) => ({ type, code })))}
            </span>
          </li>{/each}
      </ul>
    {/if}
    {#if writeReport.length}<ul class="keys">
        {#each writeReport as line}<li class="mono">{line}</li>{/each}
      </ul>{/if}
    {#if !online || snapshot?.online === false}
      <details class="help">
        <summary>{t("Connection help")}</summary>
        <ol>
          <li>
            {t("Linux needs a udev rule")}{colon()}<span class="mono">
              /etc/udev/rules.d/70-lackey.rules
            </span>{t(" (the .deb installs it; see packaging/linux for manual setup)")}
          </li>
          <li>{t("Replug the receiver after installing the rule")}</li>
          <li>
            {t("Press any key to wake the unit from standby; holding the power key turns it off")}
          </li>
        </ol>
      </details>
    {/if}
  </section>

  <div class="two">
    <section class="card">
      <h3>{t("Lighting")}</h3>
      <SettingRow label={t("Light mode")} error={rowError.lighting}>
        <Segmented
          role="light-mode"
          onCard
          options={LIGHT_MODES}
          value={info?.lighting?.mode}
          disabled={!online || !info?.lighting || busy.lighting}
          onSelect={(mode) => setLightingGlobal({ mode })}
        />
      </SettingRow>
      <SettingRow label={t("All-on brightness")}>
        <input
          type="range"
          data-role="all-on"
          aria-label={t("All-on brightness")}
          min="0"
          max="20"
          value={info?.lighting?.brightness ?? 0}
          disabled={!online || !info?.lighting || busy.lighting}
          onchange={(e) => setLightingGlobal({ brightness: Number(e.currentTarget.value) })}
        /><span class="mono">{info?.lighting?.brightness ?? "—"}</span>
      </SettingRow>
    </section>
    <section class="card">
      <h3>{t("Microphone")}</h3>
      <SettingRow label={t("Noise reduction")} error={rowError.noise}>
        <Switch
          role="noise"
          label={t("Noise reduction")}
          checked={!!power?.noiseReduction}
          disabled={!online || power?.noiseReduction == null || busy.noise}
          onChange={setNoise}
        />
      </SettingRow>
      <SettingRow label={t("Default input")} error={rowError.audio}>
        <button
          class="outline"
          data-role="default-input"
          disabled={busy.audio}
          onclick={setDefaultInput}
        >
          {t("Set as default input")}
        </button>
        {#snippet hint()}
          {#if audioSource}<span class="ok" data-role="audio-source" title={audioSource}>
              {t("Set as the system default input")}
            </span>{/if}
        {/snippet}
      </SettingRow>
    </section>
  </div>

  <div class="two">
    <section class="card">
      <h3>{t("Power")}</h3>
      <SettingRow label={t("Auto power-off")} error={rowError.sleep}>
        <Select
          role="sleep"
          label={t("Auto power-off")}
          options={SLEEP}
          value={power?.sleepDelay}
          disabled={!online || power?.sleepDelay == null || busy.sleep}
          onChange={setSleep}
        />
      </SettingRow>
      <SettingRow label={t("Standby delay")} error={rowError.standby}>
        <Select
          role="standby"
          label={t("Standby delay")}
          options={STANDBY}
          value={power?.standbyDelay}
          disabled={!online || power?.standbyDelay == null || busy.standby}
          onChange={setStandby}
        />
      </SettingRow>
    </section>
    <section class="card">
      <h3>{t("Halo wheel")}</h3>
      <SettingRow label={t("Position")}>
        <Segmented
          onCard
          options={POSITIONS}
          value={halo.position}
          onSelect={(position) => setHalo({ position })}
        />
      </SettingRow>
      <SettingRow label={t("Auto close")}>
        <Select
          role="halo-timeout"
          label={t("Auto close")}
          options={HALO_TIMEOUT}
          value={halo.timeoutSeconds}
          onChange={(timeoutSeconds) => setHalo({ timeoutSeconds })}
        />
      </SettingRow>
      <SettingRow label={t("Size")} error={rowError.halo}>
        <Segmented
          role="halo-size"
          onCard
          options={SIZES}
          value={halo.size}
          onSelect={(size) => setHalo({ size })}
        />
      </SettingRow>
    </section>
  </div>

  <section class="card">
    <h3>{t("Keymap file")}</h3>
    <SettingRow label={t("Current file")}>
      <span class="mono">{snapshot?.configPath ?? "—"}</span>
    </SettingRow>
    <SettingRow error={fileError}>
      <button
        class="outline"
        data-role="import"
        disabled={dirty}
        onclick={() => replaceWith(api.importKeymap)}
      >
        {t("Import…")}
      </button>
      <button class="outline" data-role="export" onclick={exportFile}>{t("Export…")}</button>
      <button
        class="outline"
        data-role="load-default"
        disabled={dirty}
        onclick={() => replaceWith(api.loadDefaultKeymap)}
      >
        {t("Load default keymap")}
      </button>
      <button
        class="outline"
        data-role="from-device"
        disabled={dirty || !online}
        onclick={() => replaceWith(api.keymapFromDevice)}
      >
        {t("Build from device keys")}
      </button>
      {#snippet hint()}{fileNote}{/snippet}
    </SettingRow>
    {#if dirty}
      <SettingRow>
        <span class="muted">{t("Save or discard the Keymap page's changes first")}</span>
      </SettingRow>
    {/if}
  </section>

  <section class="card">
    <h3>{t("General")}</h3>
    <SettingRow>
      {#snippet label()}<Icon name="globe" size={15} /> {t("Language")}{/snippet}
      <Select
        role="lang"
        label={t("Language")}
        options={LANGUAGES}
        value={lang()}
        onChange={setLang}
      />
    </SettingRow>
    <SettingRow label={t("Launch at login")} error={rowError.autostart}>
      <Switch
        role="autostart"
        label={t("Launch at login")}
        checked={autostart}
        onChange={setAutostart}
      />
    </SettingRow>
    <SettingRow label={t("On window close")} error={rowError.close}>
      <Segmented
        role="close"
        onCard
        options={CLOSE}
        value={closeToTray ? "tray" : "quit"}
        onSelect={(v) => setClose(v === "tray")}
      />
    </SettingRow>
    <SettingRow label={t("Appearance")}>
      <Segmented
        role="theme"
        onCard
        options={THEMES}
        value={theme}
        onSelect={(v) => {
          theme = v;
          setTheme(v);
        }}
      />
    </SettingRow>
  </section>
  <section class="card" id="updates"><UpdateCard /></section>
</div>

<style>
  .page {
    padding: 18px 22px;
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  .card {
    background: var(--card);
    border-radius: var(--r-lg);
    padding: 14px 18px;
  }
  .card h3 {
    margin: 0 0 6px;
    font-size: 16px;
    font-weight: 600;
    display: flex;
    align-items: center;
  }
  .card h3 .r {
    margin-left: auto;
  }
  .two {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 14px;
  }
  .mono {
    font-family: var(--mono);
    font-size: 13px;
    font-variant-numeric: tabular-nums;
  }
  .muted {
    color: var(--muted);
    font-size: 13px;
  }
  .ok {
    color: var(--ok);
  }
  .keys {
    list-style: none;
    margin: 4px 0 6px 154px;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
    font-size: 13px;
  }
  .keys li {
    display: flex;
    gap: 14px;
  }
  .keys .k {
    width: 100px;
    color: var(--text-2);
  }
  .help {
    margin-top: 8px;
    font-size: 13px;
    color: var(--muted);
  }
  .help summary {
    cursor: pointer;
  }
  .help ol {
    margin: 6px 0 0;
    padding-left: 20px;
  }
  input[type="range"] {
    width: 160px;
  }
</style>
