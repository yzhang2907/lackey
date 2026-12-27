<script lang="ts">
  import { onMount } from "svelte";
  import { t, lang, setLang, colon, LANGS, LANG_NAMES, type Key } from "../lib/i18n";
  import {
    api,
    type UiSnapshot,
    type UiDeviceInfo,
    type UiPower,
    type HaloSettings,
    type DeviceKeys,
  } from "../lib/tauri";
  import ConfirmDialog from "../components/ConfirmDialog.svelte";
  import Segmented from "../components/Segmented.svelte";
  import Select from "../components/Select.svelte";
  import SettingRow from "../components/SettingRow.svelte";
  import SettingSection from "../components/SettingSection.svelte";
  import Switch from "../components/Switch.svelte";
  import UpdateCard from "../components/UpdateCard.svelte";
  import { platform } from "../lib/platform";
  import { getTheme, setTheme, type Theme } from "../lib/theme";
  import { storedKeyLabel, CONTROL_NAMES } from "../model/labels";
  import type { HostKeymap } from "../model/keymap";

  /** Settings page: every change is written to the device / settings file at once and read back; failures show in red below the row's name (§6 / §9); there is no save button. */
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
  let showOnStart = $state(true);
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
    ["center", "Screen center"],
  ]);
  const START = labels<"window" | "tray">([
    ["window", "Open window"],
    ["tray", platform() === "macos" ? "Menu bar only" : "Tray only"],
  ]);
  const CLOSE = labels<"tray" | "quit">([
    ["tray", "Keep running"],
    ["quit", "Quit"],
  ]);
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
        showOnStart = s.showWindowOnStart;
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
  const setStart = (showWindowOnStart: boolean) =>
    write(
      "start",
      () => api.setSettings({ showWindowOnStart }),
      (s) => {
        showOnStart = s.showWindowOnStart;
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
  /** What to confirm before the keymap or the device's keys are replaced. */
  let question = $state<{ title: string; text: string; action: string; run: () => void } | null>(
    null,
  );
  const askToReplaceKeymap = (
    action: string,
    run: () => Promise<HostKeymap | null>,
    result = "",
  ) => {
    question = {
      title: t("Replace your keymap?"),
      text: `${t(
        "This replaces all layers, lights, apps, macros and halos. To keep them, export the current file first.",
      )} ${result}`.trim(),
      action,
      run: () => replaceWith(run),
    };
  };
  const askToWriteDevice = () => {
    question = {
      title: t("Replace the keys stored on the device?"),
      text: t(
        "The press actions of layer 0 are written to the device. It can store only keys and mouse buttons. Any other action is skipped, and the device keeps its current key there. Where layer 0 has no action, the key on the device is cleared.",
      ),
      action: t("Copy from layer 0"),
      run: writeDevice,
    };
  };
  // Keymap file: the three actions that replace it share one flow; cancelling (null) shows no message.
  let exported = $state("");
  let replaced = $state(false);
  const replaceWith = (run: () => Promise<HostKeymap | null>) => {
    replaced = false;
    return write("replace", run, (map) => {
      if (!map) return;
      onKeymapReplaced?.(map);
      replaced = true;
    });
  };
  const exportFile = () => {
    exported = "";
    return write("export", api.exportKeymap, (path) => {
      exported = path ?? "";
    });
  };
</script>

{#snippet audioHint()}
  <span data-role="audio-source" title={audioSource}>
    {t("This is now the default microphone")}
  </span>
{/snippet}

<div class="page">
  <SettingSection title={t("Device")}>
    {#snippet action()}
      <button class="ghost small" onclick={load}>{t("Refresh")}</button>
    {/snippet}
    <SettingRow label={t("Firmware")} error={rowError.device}>
      <span class="muted">{t("Device")}</span>
      <span class="mono">{info?.firmware ?? "—"}</span>
      <span class="muted second">{t("Receiver")}</span>
      <span class="mono">{info?.dongleFirmware ?? "—"}</span>
    </SettingRow>
    <SettingRow label={t("Microphone noise reduction")} error={rowError.noise}>
      <Switch
        role="noise"
        label={t("Microphone noise reduction")}
        checked={!!power?.noiseReduction}
        disabled={!online || power?.noiseReduction == null || busy.noise}
        onChange={setNoise}
      />
    </SettingRow>
    {#if platform() === "linux"}
      <SettingRow
        label={t("Microphone")}
        error={rowError.audio}
        hint={audioSource && !rowError.audio ? audioHint : undefined}
      >
        <button data-role="default-input" disabled={busy.audio} onclick={setDefaultInput}>
          {t("Use as default microphone")}
        </button>
      </SettingRow>
    {/if}
    {#if !online || snapshot?.online === false}
      <details class="help">
        <summary>{t("Connection help")}</summary>
        <ol>
          {#if platform() === "linux"}
            <li>
              {t("Linux needs a udev rule")}{colon()}<span class="mono">
                /etc/udev/rules.d/70-lackey.rules
              </span>{t(" (the .deb installs it; see packaging/linux for manual setup)")}
            </li>
            <li>{t("Replug the receiver after installing the rule")}</li>
          {:else}
            <li>{t("Plug in the receiver")}</li>
          {/if}
          <li>
            {t("Press any key to wake the device; holding the power button turns it off")}
          </li>
        </ol>
      </details>
    {/if}
  </SettingSection>

  <SettingSection title={t("Battery")}>
    <SettingRow
      label={t("Go idle after")}
      hint={idle === 0
        ? t("The device stays awake and its battery drains faster")
        : t("Saves battery. The next press wakes the device and sends the key stored on it")}
      error={rowError.idle}
    >
      <Select
        role="idle"
        label={t("Go idle after")}
        options={IDLE}
        value={idle}
        onChange={setIdle}
      />
    </SettingRow>
    <SettingRow label={t("Then sleep after")} error={rowError.standby}>
      <Select
        role="standby"
        label={t("Then sleep after")}
        options={STANDBY}
        value={power?.standbyDelay}
        disabled={!online || power?.standbyDelay == null || busy.standby}
        onChange={setStandby}
      />
    </SettingRow>
    <SettingRow label={t("Turn off after")} error={rowError.sleep}>
      <Select
        role="sleep"
        label={t("Turn off after")}
        options={SLEEP}
        value={power?.sleepDelay}
        disabled={!online || power?.sleepDelay == null || busy.sleep}
        onChange={setSleep}
      />
    </SettingRow>
  </SettingSection>

  <SettingSection title={t("Stored on the device")}>
    <SettingRow
      label={t("Keys without Lackey")}
      hint={t(
        "The device uses these when Lackey is not running, and for the first press after it goes idle",
      )}
      error={rowError.deviceKeys}
    >
      <button data-role="read-device" disabled={!online || busy.deviceKeys} onclick={readDevice}>
        {t("Show")}
      </button>
      <button
        data-role="write-device"
        disabled={!online || busy.deviceKeys}
        onclick={askToWriteDevice}
      >
        {t("Copy from layer 0…")}
      </button>
    </SettingRow>
    {#if deviceKeys}
      <ul class="keys">
        {#each deviceKeys as [index, entries]}
          <li>
            <span class="muted">{t(CONTROL_NAMES[index] ?? "")}</span>
            <span>{storedKeyLabel(entries)}</span>
          </li>
        {/each}
      </ul>
    {/if}
    {#if writeReport.length}
      <ul class="keys">
        {#each writeReport as line}<li class="line">{line}</li>{/each}
      </ul>
    {/if}
  </SettingSection>

  <SettingSection title={t("Halo")}>
    <SettingRow label={t("Position")}>
      <Segmented
        options={POSITIONS}
        value={halo.position}
        onSelect={(position) => setHalo({ position })}
      />
    </SettingRow>
    <SettingRow label={t("Size")} error={rowError.halo}>
      <Segmented
        role="halo-size"
        options={SIZES}
        value={halo.size}
        onSelect={(size) => setHalo({ size })}
      />
    </SettingRow>
    <SettingRow label={t("Close after")}>
      <Select
        role="halo-timeout"
        label={t("Close after")}
        options={HALO_TIMEOUT}
        value={halo.timeoutSeconds}
        onChange={(timeoutSeconds) => setHalo({ timeoutSeconds })}
      />
    </SettingRow>
  </SettingSection>

  <SettingSection title={t("Keymap file")}>
    <SettingRow
      label={t("Current file")}
      hint={exported ? t("Exported to {path}", { path: exported }) : (snapshot?.configPath ?? "—")}
      error={rowError.export}
    >
      <button data-role="export" onclick={exportFile}>{t("Export…")}</button>
    </SettingRow>
    <SettingRow
      label={t("Replace keymap")}
      hint={dirty ? t("Save or discard your changes first") : replaced ? t("Keymap replaced") : ""}
      error={rowError.replace}
    >
      <button
        data-role="import"
        disabled={dirty}
        onclick={() => askToReplaceKeymap(t("Choose file…"), api.importKeymap)}
      >
        {t("Import file…")}
      </button>
      <button
        data-role="load-default"
        disabled={dirty}
        onclick={() => askToReplaceKeymap(t("Replace keymap"), api.loadDefaultKeymap)}
      >
        {t("Reset to default…")}
      </button>
      <button
        data-role="from-device"
        disabled={dirty || !online}
        onclick={() =>
          askToReplaceKeymap(
            t("Replace keymap"),
            api.keymapFromDevice,
            t("The new keymap has only the six actions stored on the device."),
          )}
      >
        {t("Use the device's stored keys…")}
      </button>
    </SettingRow>
  </SettingSection>

  <SettingSection title={t("General")}>
    <SettingRow label={t("Language")}>
      <Select
        role="lang"
        label={t("Language")}
        options={LANGUAGES}
        value={lang()}
        onChange={setLang}
      />
    </SettingRow>
    <SettingRow label={t("Appearance")}>
      <Segmented
        role="theme"
        options={THEMES}
        value={theme}
        onSelect={(v) => {
          theme = v;
          setTheme(v);
        }}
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
    <SettingRow label={t("When Lackey starts")} error={rowError.start}>
      <Segmented
        role="start"
        options={START}
        value={showOnStart ? "window" : "tray"}
        onSelect={(v) => setStart(v === "window")}
      />
    </SettingRow>
    <SettingRow label={t("When you close the window")} error={rowError.close}>
      <Segmented
        role="close"
        options={CLOSE}
        value={closeToTray ? "tray" : "quit"}
        onSelect={(v) => setClose(v === "tray")}
      />
    </SettingRow>
  </SettingSection>

  <UpdateCard />
</div>

{#if question}
  <ConfirmDialog
    title={question.title}
    text={question.text}
    action={question.action}
    onConfirm={() => {
      const run = question?.run;
      question = null;
      run?.();
    }}
    onCancel={() => (question = null)}
  />
{/if}

<style>
  .page {
    display: flex;
    flex-direction: column;
    gap: var(--s-5);
    width: 100%;
    max-width: calc(720px + 2 * var(--s-5));
    margin: 0 auto;
    padding: var(--s-5);
  }
  .muted,
  .mono,
  .keys,
  .help {
    font-size: var(--fs-control);
  }
  .second {
    margin-left: var(--s-3);
  }
  .keys {
    display: flex;
    flex-direction: column;
    gap: var(--s-1);
    margin: 0;
    padding: 0 0 var(--s-3);
    list-style: none;
  }
  .keys li {
    display: grid;
    grid-template-columns: 112px 1fr;
    gap: var(--s-3);
  }
  .keys .line {
    display: block;
  }
  .help {
    padding: var(--s-3) 0;
    border-top: 1px solid var(--line);
    color: var(--muted);
  }
  .help summary {
    cursor: pointer;
  }
  .help ol {
    margin: var(--s-2) 0 0;
    padding-left: var(--s-5);
  }
</style>
