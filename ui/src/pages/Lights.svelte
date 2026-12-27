<script lang="ts">
  import DevicePage from "../components/DevicePage.svelte";
  import Icon from "../components/Icon.svelte";
  import LightPresets from "../components/LightPresets.svelte";
  import Segmented from "../components/Segmented.svelte";
  import Slider from "../components/Slider.svelte";
  import Switch from "../components/Switch.svelte";
  import { t, type Key } from "../lib/i18n";
  import { api, type UiLighting, type UiSnapshot } from "../lib/tauri";
  import {
    effectiveLighting,
    hasOwnLighting,
    setFollowBase,
    setLightEffect,
    setLighting,
    type Draft,
  } from "../model/draft";
  import { hasLight, hasToggleHold, type LightMode } from "../model/keymap";
  import { LIGHT_NAMES } from "../model/labels";

  /** The lights of each layer, which are part of the keymap, and the device's own switch for all of them. */
  let {
    draft = $bindable(),
    snapshot,
    activeLayers = [],
  }: { draft: Draft; snapshot: UiSnapshot | null; activeLayers?: number[] } = $props();

  // The device's light modes. The third one, all lights on, ignores the keymap like "off" does.
  const ALL_OFF = 0;
  const BY_LAYER = 2;
  const MAX_BRIGHTNESS = 20;
  const MODES: [LightMode, Key][] = [
    ["off", "Off"],
    ["solid", "Solid"],
    ["breathe", "Breathe"],
  ];
  const TRIGGERS: [LightMode, Key][] = [
    ["press", "Press|light"],
    ["toggleHold", "Toggle hold"],
    ["turn", "Turn"],
  ];
  const labelled = (modes: [LightMode, Key][]) =>
    modes.map(([value, name]) => ({ value, label: t(name) }));
  // "Trigger on" stands for all triggers, and picks the first one.
  const FIRST_TRIGGER = TRIGGERS[0]![0];
  const MODE_OPTIONS = labelled([...MODES, [FIRST_TRIGGER, "Trigger on"]]);
  const KNOB = 3;
  const TRIGGER_OPTIONS = labelled(TRIGGERS);
  const triggersOf = (light: number) =>
    TRIGGER_OPTIONS.filter(({ value }) => light === KNOB || value !== "turn").map((o) =>
      o.value === "toggleHold" && draft.map && !hasToggleHold(draft.map, light)
        ? { ...o, disabled: true, title: t("Set it to Toggle hold on the Keymap page first") }
        : o,
    );
  const isTrigger = (mode?: LightMode) => TRIGGERS.some(([value]) => value === mode);
  const layer = $derived(draft.selection.layer);
  const lighting = $derived(draft.map ? effectiveLighting(draft.map, layer) : null);

  let device = $state<UiLighting | null>(null);
  let error = $state("");
  let busy = $state(false);
  const online = $derived(!!snapshot?.connected && snapshot.online !== false);
  async function run(request: () => Promise<UiLighting | null>) {
    busy = true;
    try {
      device = await request();
      error = "";
    } catch (e) {
      error = String(e);
    } finally {
      busy = false;
    }
  }
  $effect(() => {
    if (online) run(async () => (await api.deviceInfo()).lighting);
  });
  const setLights = (on: boolean) => {
    if (!device) return;
    const wanted = { ...device, mode: on ? BY_LAYER : ALL_OFF };
    return run(() => api.setLighting(wanted));
  };
  const setMode = (light: number, mode: LightMode) => {
    // A trigger has no slider, so it is always fully bright.
    const brightness = (!isTrigger(mode) && lighting?.lights[light]?.brightness) || MAX_BRIGHTNESS;
    draft = setLightEffect(draft, light, mode === "off" ? { mode } : { mode, brightness });
  };
</script>

<DevicePage bind:draft {activeLayers} evenCards>
  {#snippet bar()}
    <div class="bar">
      {#if error}<span class="error" role="alert">{error}</span>{/if}
      {#if layer !== 0 && draft.map}
        <label>
          {t("Same lights as layer 0")}
          <Switch
            role="follow"
            label={t("Same lights as layer 0")}
            checked={!hasOwnLighting(draft.map, layer)}
            onChange={(follow) => (draft = setFollowBase(draft, follow))}
          />
        </label>
      {/if}
      <label title={t("Applies to every layer right away")}>
        {t("All lights")}
        <Switch
          role="lights"
          label={t("All lights")}
          checked={device?.mode === BY_LAYER}
          disabled={!online || !device || busy}
          onChange={setLights}
        />
      </label>
    </div>
  {/snippet}
  {#snippet cards()}
    {#each [KNOB, 0, 1, 2] as i}
      {@const light = lighting?.lights[i]}
      <div class="light" data-control={i}>
        <span>{t(LIGHT_NAMES[i]!)}</span>
        <Segmented
          dense
          disabled={!hasLight(i)}
          options={MODE_OPTIONS}
          value={!hasLight(i) ? null : isTrigger(light?.mode) ? FIRST_TRIGGER : light?.mode}
          onSelect={(mode) => {
            if (!(isTrigger(mode) && isTrigger(light?.mode))) setMode(i, mode);
          }}
        />
        {#if !hasLight(i)}
          <span class="muted note">{t("This key has no light")}</span>
        {:else if light && isTrigger(light.mode)}
          <div class="triggers">
            <Segmented
              dense
              role="trigger"
              options={triggersOf(i)}
              value={light.mode}
              onSelect={(mode) => setMode(i, mode)}
            />
          </div>
        {:else if light && light.mode !== "off"}
          <span class="muted" title={t("Brightness")}><Icon name="brightness" /></span>
          <Slider
            label={`${t(LIGHT_NAMES[i]!)} ${t("Brightness")}`}
            max={MAX_BRIGHTNESS}
            value={light.brightness}
            onInput={(brightness) => (draft = setLightEffect(draft, i, { brightness }))}
          />
        {/if}
      </div>
    {/each}
  {/snippet}
  <div class="lower">
    <LightPresets {lighting} onPick={(l) => (draft = setLighting(draft, l))} />
  </div>
</DevicePage>

<style>
  .bar,
  .bar label {
    display: flex;
    align-items: center;
    font-size: var(--fs-control);
  }
  .bar {
    gap: var(--s-5);
  }
  .bar label {
    gap: var(--s-2);
    white-space: nowrap;
  }
  .error {
    color: var(--bad);
  }
  /* The column is as wide as the device and its cards above. */
  .lower {
    display: grid;
    flex: 1;
    grid-template-columns: 748px;
    align-content: start;
    justify-content: center;
    gap: var(--s-4);
    min-height: 0;
    padding: var(--s-4) var(--s-5);
    overflow-y: auto;
    border-top: 1px solid var(--line);
  }
  .triggers {
    grid-column: 3 / -1;
    justify-self: end;
  }
  .note {
    grid-column: 3 / -1;
    font-size: var(--fs-control);
  }
  .light {
    display: grid;
    grid-template-columns: 88px auto auto minmax(0, 1fr);
    align-items: center;
    column-gap: var(--s-3);
    padding: 0 var(--s-5);
  }
</style>
