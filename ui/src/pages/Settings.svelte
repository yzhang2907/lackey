<script lang="ts">
  import { onMount } from "svelte";
  import { t, lang, setLang, colon, LANGS, LANG_NAMES, type Key, type Lang } from "../lib/i18n";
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
  let note = $state("");
  let halo = $state<HaloSettings>({ position: "pointer", timeoutSeconds: 4, size: "medium" });
  let theme = $state<Theme>(getTheme());
  /** One error per row (key = row name). */
  let rowError = $state<Record<string, string>>({});
  let audioSource = $state("");
  let deviceKeys = $state<DeviceKeys | null>(null);
  let writeReport = $state<string[]>([]);
  const THEMES: [Theme, Key][] = [
    ["system", "System"],
    ["dark", "Dark"],
    ["light", "Light"],
  ];
  const SIZES: [HaloSettings["size"], Key][] = [
    ["small", "Small"],
    ["medium", "Medium"],
    ["large", "Large"],
  ];
  const IDLE = [0, 1, 5, 10, 15, 30, 60];
  const SLEEP = [0, 3600, 7200, 10800, 14400];
  const STANDBY = [60, 120, 300, 600, 1800];
  const modeName: Key[] = ["Off (all lights)", "All on", "Work"];
  const sleepLabel = (s: number) => (s === 0 ? t("Never") : `${s / 3600} ${t("h")}`);

  async function load() {
    try {
      [info, power] = await Promise.all([api.deviceInfo(), api.powerInfo()]);
    } catch (e) {
      note = String(e);
    }
    try {
      const s = await api.getSettings();
      idle = s.idleMinutes;
      halo = s.halo;
      closeToTray = s.closeToTray;
      autostart = await api.getAutostart();
    } catch {
      /* mock */
    }
  }
  onMount(load);

  /** Rows being written: their controls are disabled during the write, so repeated writes do not queue up within the 15 s timeout window. */
  let busy = $state<Record<string, boolean>>({});
  /** Run one device write: on success clear the row's error and pass the value read back to apply; on failure put the error on the row and revert (the control returns to its value before the write). */
  async function write<T>(
    row: string,
    run: () => Promise<T>,
    apply: (v: T) => void,
    revert?: () => void,
  ) {
    busy = { ...busy, [row]: true };
    try {
      const v = await run();
      rowError = { ...rowError, [row]: "" };
      apply(v);
    } catch (e) {
      rowError = { ...rowError, [row]: String(e) };
      revert?.();
    } finally {
      busy = { ...busy, [row]: false };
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
  // Selects: on failure set the DOM value back to the last value read (Svelte does not reset an unchanged value).
  const setSleep = (el: HTMLSelectElement) =>
    write(
      "sleep",
      () => api.setSleepDelay(Number(el.value)),
      (v) => {
        if (power) power = { ...power, sleepDelay: v };
      },
      () => {
        el.value = String(power?.sleepDelay ?? "");
      },
    );
  const setStandby = (el: HTMLSelectElement) =>
    write(
      "standby",
      () => api.setStandbyDelay(Number(el.value)),
      (v) => {
        if (power) power = { ...power, standbyDelay: v };
      },
      () => {
        el.value = String(power?.standbyDelay ?? "");
      },
    );
  // There is no "Capture" row: the `2a` flag cannot be changed and does not reflect whether the microphone can record (tested 2026-10-20), see docs/02 §8.
  // The click has already flipped the switch's DOM state, so write it back explicitly after reading back; otherwise the UI stays "on" when the value read back is unchanged.
  const setNoise = (el: HTMLInputElement) =>
    write(
      "noise",
      () => api.setNoiseReduction(el.checked ? 1 : 0),
      (v) => {
        el.checked = !!v;
        if (power) power = { ...power, noiseReduction: v };
      },
      () => {
        el.checked = !!power?.noiseReduction;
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
  async function changeIdle(e: Event) {
    idle = Number((e.target as HTMLSelectElement).value);
    try {
      await api.setSettings({ idleMinutes: idle });
      rowError = { ...rowError, idle: "" };
    } catch (err) {
      rowError = { ...rowError, idle: String(err) };
    }
  }
  async function setHalo(patch: Partial<HaloSettings>) {
    try {
      halo = (await api.setSettings({ halo: patch })).halo;
      rowError = { ...rowError, halo: "" };
    } catch (e) {
      rowError = { ...rowError, halo: String(e) };
    }
  }
  async function setClose(tray: boolean) {
    try {
      closeToTray = (await api.setSettings({ closeToTray: tray })).closeToTray;
      rowError = { ...rowError, close: "" };
    } catch (e) {
      rowError = { ...rowError, close: String(e) };
    }
  }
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
  async function changeAutostart() {
    try {
      autostart = await api.setAutostart(autostart);
    } catch (e) {
      note = String(e);
    }
  }
</script>

<div class="page">
  <section class="card">
    <h3>{t("Vibe Key")} <span class="r"><button onclick={load}>{t("Refresh")}</button></span></h3>
    <div class="row">
      <span class="k">{t("Firmware")}</span><span class="v">
        <span class="muted">{t("Key unit")}</span><span class="mono">
          {info?.firmware ?? "—"}
        </span><span class="muted">{t("Receiver")}</span><span class="mono">
          {info?.dongleFirmware ?? "—"}
        </span>
      </span>
    </div>
    <div class="row">
      <span class="k" title={t("After this long without input, the device uses its own keys")}>
        {t("Idle timeout")}
      </span><span class="v">
        <select data-role="idle" value={String(idle)} onchange={changeIdle}>
          {#each IDLE as m}<option value={String(m)}>
              {m === 0 ? t("Never") : `${m} ${t("min")}`}
            </option>{/each}
        </select>
      </span>{#if rowError.idle}<span class="h bad">{rowError.idle}</span>{/if}
    </div>
    <div class="row">
      <span class="k">{t("Device key table")}</span><span class="v">
        <button data-role="write-device" disabled={!snapshot?.connected} onclick={writeDevice}>
          {t("Write to device")}
        </button><button
          data-role="read-device"
          disabled={!snapshot?.connected}
          onclick={readDevice}
        >
          {t("Read from device")}
        </button>
      </span>{#if rowError.deviceKeys}<span class="h bad">{rowError.deviceKeys}</span>{/if}
    </div>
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
    {#if !snapshot?.connected || snapshot.online === false}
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
      <div class="row">
        <span class="k">{t("Light mode")}</span><span class="v">
          <span class="seg">
            {#each [0, 1, 2] as m}<button
                data-light-mode={m}
                title={m === 2 ? t("Uses the layer backlight set on the Keymap page") : undefined}
                class:on={info?.lighting?.mode === m}
                disabled={!online || !info?.lighting || busy.lighting}
                onclick={() => setLightingGlobal({ mode: m })}
              >
                {t(modeName[m]!)}
              </button>{/each}
          </span>
        </span>{#if rowError.lighting}<span class="h bad">{rowError.lighting}</span>{/if}
      </div>
      <div class="row">
        <span class="k">{t("All-on brightness")}</span><span class="v">
          <input
            type="range"
            data-role="all-on"
            min="0"
            max="20"
            value={info?.lighting?.brightness ?? 0}
            disabled={!online || !info?.lighting || busy.lighting}
            onchange={(e) =>
              setLightingGlobal({ brightness: Number((e.target as HTMLInputElement).value) })}
          /><span class="mono">{info?.lighting?.brightness ?? "—"}</span>
        </span>
      </div>
    </section>
    <section class="card">
      <h3>{t("Microphone")}</h3>
      <div class="row">
        <span class="k">{t("Noise reduction")}</span><span class="v">
          <input
            class="switch"
            type="checkbox"
            data-role="noise"
            aria-label={t("Noise reduction")}
            checked={!!power?.noiseReduction}
            disabled={!online || power?.noiseReduction == null || busy.noise}
            onchange={(e) => setNoise(e.target as HTMLInputElement)}
          />
        </span>{#if rowError.noise}<span class="h bad">{rowError.noise}</span>{/if}
      </div>
      <div class="row">
        <span class="k">{t("Default input")}</span><span class="v">
          <button data-role="default-input" disabled={busy.audio} onclick={setDefaultInput}>
            {t("Set as default input")}
          </button>
        </span>{#if rowError.audio}<span class="h bad">
            {rowError.audio}
          </span>{:else if audioSource}<span
            class="h ok"
            data-role="audio-source"
            title={audioSource}
          >
            {t("Set as the system default input")}
          </span>{/if}
      </div>
    </section>
  </div>

  <div class="two">
    <section class="card">
      <h3>{t("Power")}</h3>
      <div class="row">
        <span class="k">{t("Auto power-off")}</span><span class="v">
          <select
            data-role="sleep"
            value={String(power?.sleepDelay ?? "")}
            disabled={!online || power?.sleepDelay == null || busy.sleep}
            onchange={(e) => setSleep(e.target as HTMLSelectElement)}
          >
            {#if power?.sleepDelay == null}<option value="">—</option>{/if}{#each SLEEP as s}<option
                value={String(s)}
              >
                {sleepLabel(s)}
              </option>{/each}
          </select>
        </span>{#if rowError.sleep}<span class="h bad">{rowError.sleep}</span>{/if}
      </div>
      <div class="row">
        <span class="k">{t("Standby delay")}</span><span class="v">
          <select
            data-role="standby"
            value={String(power?.standbyDelay ?? "")}
            disabled={!online || power?.standbyDelay == null || busy.standby}
            onchange={(e) => setStandby(e.target as HTMLSelectElement)}
          >
            {#if power?.standbyDelay == null}<option value="">
                —
              </option>{/if}{#each STANDBY as s}<option value={String(s)}>
                {s / 60}
                {t("min")}
              </option>{/each}
          </select>
        </span>{#if rowError.standby}<span class="h bad">{rowError.standby}</span>{/if}
      </div>
    </section>
    <section class="card">
      <h3>{t("Halo wheel")}</h3>
      <div class="row">
        <span class="k">{t("Position")}</span><span class="v">
          <span class="seg">
            <button
              class:on={halo.position === "pointer"}
              onclick={() => setHalo({ position: "pointer" })}
            >
              {t("Around the pointer")}
            </button>
            <button
              class:on={halo.position === "center"}
              onclick={() => setHalo({ position: "center" })}
            >
              {t("Screen centre")}
            </button>
          </span>
        </span>
      </div>
      <div class="row">
        <span class="k">{t("Auto close")}</span><span class="v">
          <select
            data-role="halo-timeout"
            value={String(halo.timeoutSeconds)}
            onchange={(e) =>
              setHalo({ timeoutSeconds: Number((e.target as HTMLSelectElement).value) })}
          >
            {#each [2, 4, 6, 10] as s}<option value={String(s)}>{s} {t("s")}</option>{/each}
          </select>
        </span>
      </div>
      <div class="row">
        <span class="k">{t("Size")}</span><span class="v">
          <span class="seg">
            {#each SIZES as [v, name]}<button
                class:on={halo.size === v}
                onclick={() => setHalo({ size: v })}
              >
                {t(name)}
              </button>{/each}
          </span>
        </span>{#if rowError.halo}<span class="h bad">{rowError.halo}</span>{/if}
      </div>
    </section>
  </div>

  <section class="card">
    <h3>{t("Keymap file")}</h3>
    <div class="row">
      <span class="k">{t("Current file")}</span><span class="v mono">
        {snapshot?.configPath ?? "—"}
      </span>
    </div>
    <div class="row">
      <span class="k"></span><span class="v wrap">
        <button data-role="import" disabled={dirty} onclick={() => replaceWith(api.importKeymap)}>
          {t("Import…")}
        </button>
        <button data-role="export" onclick={exportFile}>{t("Export…")}</button>
        <button
          data-role="load-default"
          disabled={dirty}
          onclick={() => replaceWith(api.loadDefaultKeymap)}
        >
          {t("Load default keymap")}
        </button>
        <button
          data-role="from-device"
          disabled={dirty || !snapshot?.connected}
          onclick={() => replaceWith(api.keymapFromDevice)}
        >
          {t("Build from device keys")}
        </button>
      </span>{#if fileError}<span class="h bad">{fileError}</span>{:else if fileNote}<span
          class="h"
        >
          {fileNote}
        </span>{:else if dirty}<span class="h">
          {t("Save or discard the Keymap page's changes first")}
        </span>{/if}
    </div>
    {#if dirty && (fileError || fileNote)}<div class="row">
        <span class="k"></span><span class="v muted">
          {t("Save or discard the Keymap page's changes first")}
        </span>
      </div>{/if}
  </section>

  <section class="card">
    <h3>{t("General")}</h3>
    <div class="row">
      <span class="k"><Icon name="globe" size={15} /> {t("Language")}</span><span class="v">
        <select
          data-role="lang"
          aria-label={t("Language")}
          value={lang()}
          onchange={(e) => setLang((e.target as HTMLSelectElement).value as Lang)}
        >
          {#each LANGS as l}<option value={l}>{LANG_NAMES[l]}</option>{/each}
        </select>
      </span>
    </div>
    <div class="row">
      <span class="k">{t("Launch at login")}</span><span class="v">
        <input
          class="switch"
          type="checkbox"
          data-role="autostart"
          aria-label={t("Launch at login")}
          bind:checked={autostart}
          onchange={changeAutostart}
        />
      </span>
    </div>
    <div class="row">
      <span class="k">{t("On window close")}</span><span class="v">
        <span class="seg">
          <button data-close="tray" class:on={closeToTray} onclick={() => setClose(true)}>
            {t("Stay in tray")}
          </button>
          <button data-close="quit" class:on={!closeToTray} onclick={() => setClose(false)}>
            {t("Quit")}
          </button>
        </span>
      </span>{#if rowError.close}<span class="h bad">{rowError.close}</span>{/if}
    </div>
    <div class="row">
      <span class="k">{t("Appearance")}</span><span class="v">
        <span class="seg">
          {#each THEMES as [v, name]}<button
              data-theme-choice={v}
              class:on={theme === v}
              onclick={() => {
                theme = v;
                setTheme(v);
              }}
            >
              {t(name)}
            </button>{/each}
        </span>
      </span>
    </div>
  </section>
  <section class="card" id="updates"><UpdateCard /></section>
  {#if note}<p class="bad">{note}</p>{/if}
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
  .card h3 .r button {
    background: transparent;
    box-shadow: inset 0 0 0 1px var(--line-strong);
    padding: 4px 12px;
    font-size: 13px;
    font-weight: 500;
    color: var(--text-2);
  }
  .card h3 .r button:hover {
    background: var(--card-on);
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
  /* Switch: a native checkbox drawn as a sliding switch. */
  .switch {
    appearance: none;
    width: 36px;
    height: 20px;
    border-radius: 999px;
    background: var(--card-on);
    border: 0;
    padding: 0;
    position: relative;
    cursor: pointer;
    margin: 0;
  }
  .switch::after {
    content: "";
    position: absolute;
    top: 2px;
    left: 2px;
    width: 16px;
    height: 16px;
    border-radius: 50%;
    background: var(--text);
    transition: left 120ms;
  }
  .switch:checked {
    background: var(--accent);
  }
  .switch:checked::after {
    left: 18px;
    background: var(--accent-text);
  }
  .row {
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 6px 0;
  }
  .k {
    width: 140px;
    color: var(--text-2);
  }
  .v {
    display: flex;
    align-items: center;
    gap: 10px;
    flex: 1;
  }
  /* Hints on the right take at most about half the width and may wrap; they must not squash the controls on the left. */
  .h {
    color: var(--muted);
    font-size: 12px;
    margin-left: auto;
    max-width: 45%;
    text-align: right;
    overflow-wrap: anywhere;
  }
  .h.ok {
    color: var(--ok);
  }
  .v > button,
  .v > select,
  .v > .seg {
    flex: none;
    white-space: nowrap;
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
  .bad {
    color: var(--bad);
  }
  .seg {
    display: inline-flex;
    background: var(--bg);
    border-radius: var(--r-md);
    padding: 3px;
    gap: 2px;
  }
  .seg button {
    background: none;
    padding: 5px 12px;
    font-size: 13px;
  }
  .seg button:hover {
    background: var(--card-on);
  }
  .seg button.on {
    background: var(--card-on);
    color: var(--accent-ink);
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
  .h.bad {
    color: var(--bad);
  }
  .v input[type="range"] {
    width: 160px;
  }
  .v.wrap {
    flex-wrap: wrap;
  }
  /* Action buttons inside cards: the card colour is invisible on a card background, so use an outline. */
  .v > button {
    background: transparent;
    box-shadow: inset 0 0 0 1px var(--line-strong);
    padding: 5px 12px;
    font-size: 13px;
  }
  .v > button:hover {
    background: var(--card-on);
  }
</style>
