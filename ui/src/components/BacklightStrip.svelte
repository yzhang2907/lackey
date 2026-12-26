<script lang="ts">
  import { t, colon, type Key } from "../lib/i18n";
  import Icon from "./Icon.svelte";
  import Segmented from "./Segmented.svelte";
  import Slider from "./Slider.svelte";
  import Switch from "./Switch.svelte";
  import { LIGHT_NAMES } from "../model/labels";
  import type { LayerLighting, LightEffect, LightMode } from "../model/keymap";
  let {
    layer,
    lighting,
    own,
    onEffect,
    onFollow,
    onClearBase,
  }: {
    layer: number;
    lighting: LayerLighting | null;
    own: boolean;
    onEffect: (light: number, patch: Partial<LightEffect>) => void;
    onFollow: (follow: boolean) => void;
    onClearBase: () => void;
  } = $props();
  let expanded = $state(false);
  let wrap = $state<HTMLDivElement | null>(null);
  // The expanded editor is a popover: clicking outside or pressing Esc closes it.
  $effect(() => {
    if (!expanded) return;
    const onDown = (e: MouseEvent) => {
      if (wrap && !wrap.contains(e.target as Node)) expanded = false;
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") expanded = false;
    };
    window.addEventListener("mousedown", onDown);
    window.addEventListener("keydown", onKey);
    return () => {
      window.removeEventListener("mousedown", onDown);
      window.removeEventListener("keydown", onKey);
    };
  });
  const MODES: LightMode[] = ["off", "solid", "breathe"];
  const modeName: Record<LightMode, Key> = {
    off: "Off (one light)",
    solid: "Solid",
    breathe: "Breathe",
  };
  // The top key (index 0) on the AU05 has no visible light (tested 2026-10-18: it stays dark even when written directly), so it is not
  // listed; records still keep four lights for format compatibility.
  const VISIBLE = [1, 2, 3];
</script>

<div class="wrap" bind:this={wrap}>
  <div class="strip">
    <span class="muted">{t("Layer backlight")}</span>
    {#if layer !== 0 && !own}
      <span>{t("Follow Layer 0")}</span>
    {:else if lighting}
      {#each VISIBLE as i}
        {@const l = lighting.lights[i]!}
        <span
          class="lamp"
          data-mode={l.mode}
          title={l.mode === "off" ? undefined : `${t("Brightness")}${colon()}${l.brightness}`}
        >
          <span class="muted">{t(LIGHT_NAMES[i]!)}</span>
          {t(modeName[l.mode])}
        </span>
      {/each}
    {:else}
      <span title={t("Lackey leaves the lights as they are")}>{t("Not set")}</span>
    {/if}
    <button
      class="toggle"
      class:open={expanded}
      aria-expanded={expanded}
      title={expanded ? t("Collapse") : t("Edit")}
      onclick={() => (expanded = !expanded)}
    >
      {t("Edit")}<span class="chev"><Icon name="chevron" size={14} /></span>
    </button>
  </div>
  {#if expanded}
    <div class="editor">
      {#each VISIBLE as i}
        {@const l = lighting?.lights[i] ?? { mode: "off", brightness: 0 }}
        <div class="light">
          <span class="muted">{t(LIGHT_NAMES[i]!)}</span>
          <Segmented
            options={MODES.map((m) => ({ value: m, label: t(modeName[m]) }))}
            value={l.mode}
            onSelect={(m) =>
              onEffect(i, m === "off" ? { mode: m } : { mode: m, brightness: l.brightness || 20 })}
          />
          <Slider
            label={`${t(LIGHT_NAMES[i]!)} ${t("Brightness")}`}
            max={20}
            value={l.brightness}
            disabled={l.mode === "off"}
            onInput={(brightness) => onEffect(i, { brightness })}
          />
        </div>
      {/each}
      {#if layer !== 0}
        <div class="foot">
          {t("Follow Layer 0")}
          <Switch role="follow" label={t("Follow Layer 0")} checked={!own} onChange={onFollow} />
        </div>
      {:else if lighting}
        <div class="foot">
          <button class="danger" onclick={onClearBase}>{t("Remove backlight")}</button>
        </div>
      {/if}
    </div>
  {/if}
</div>

<style>
  .wrap {
    position: relative;
  }
  .strip {
    display: flex;
    align-items: center;
    gap: var(--s-4);
    font-size: var(--fs-control);
    white-space: nowrap;
  }
  .chev {
    display: inline-flex;
    transition: transform 150ms;
  }
  .open .chev {
    transform: rotate(180deg);
  }
  /* Popover: hangs below the status strip, right-aligned, without pushing the content below. */
  .editor {
    position: absolute;
    top: calc(100% + var(--s-2));
    right: 0;
    z-index: 30;
    display: flex;
    flex-direction: column;
    gap: var(--s-3);
    padding: var(--s-4);
    background: var(--popover);
    border-radius: var(--r-lg);
    box-shadow:
      0 0 0 1px var(--line),
      var(--shadow-pop);
    font-size: var(--fs-control);
  }
  .light {
    display: grid;
    grid-template-columns: 88px auto auto;
    align-items: center;
    gap: var(--s-4);
  }
  .foot {
    display: flex;
    align-items: center;
    justify-content: space-between;
    min-height: var(--h-control);
  }
</style>
