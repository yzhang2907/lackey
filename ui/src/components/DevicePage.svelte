<script lang="ts">
  import type { Snippet } from "svelte";
  import BottomBar from "./BottomBar.svelte";
  import DeviceView from "./DeviceView.svelte";
  import LayerBar from "./LayerBar.svelte";
  import { api } from "../lib/tauri";
  import { t } from "../lib/i18n";
  import { effectiveLighting, markSaved, revert, select, type Draft } from "../model/draft";

  /**
   * What the pages that edit the keymap share: the layer bar, the picture of the device with one card
   * for each of its controls, and the bar that saves or discards the draft.
   */
  let {
    draft = $bindable(),
    activeLayers = [],
    selectedIndex = null,
    onPick,
    bar,
    cards,
    children,
  }: {
    draft: Draft;
    activeLayers?: number[];
    /** The control whose card is marked. */
    selectedIndex?: number | null;
    onPick?: (index: number) => void;
    /** Right end of the layer bar. */
    bar?: Snippet;
    /** Four elements, from top to bottom: knob, top key, middle key, bottom key. */
    cards: Snippet;
    /** Below the device. */
    children?: Snippet;
  } = $props();
  // Leader lines: the controls of a card, their height on the picture, and the middle of the card.
  const LEADERS: [number[], number, number][] = [
    [[3, 4, 5], 84, 50],
    [[0], 151, 137],
    [[1], 201, 201],
    [[2], 248, 265],
  ];
  const layer = $derived(draft.selection.layer);
  const lights = $derived(draft.map ? (effectiveLighting(draft.map, layer)?.lights ?? null) : null);
  let saving = $state(false);
  let message = $state("");
  let error = $state(false);
  async function save() {
    if (!draft.map) return;
    saving = true;
    error = false;
    message = "";
    try {
      await api.validateKeymap(draft.map);
      await api.saveKeymap(draft.map);
      draft = markSaved(draft);
      message = t("Saved");
    } catch (e) {
      error = true;
      message = String(e);
    } finally {
      saving = false;
    }
  }
</script>

{#if !draft.map}
  <p class="empty">{t("Disconnected")}</p>
{:else}
  <div class="page">
    <LayerBar
      {layer}
      active={activeLayers}
      onSelect={(l) => {
        draft = select(draft, { ...draft.selection, layer: l });
      }}
      right={bar}
    />
    <section class="stage">
      <DeviceView
        {lights}
        selectedIndex={selectedIndex !== null && selectedIndex < 4 ? selectedIndex : null}
        {onPick}
      />
      <svg class="leader" viewBox="0 0 48 295" width="48" height="295" aria-hidden="true">
        {#each LEADERS as [indices, from, to]}
          {@const sel = selectedIndex !== null && indices.includes(selectedIndex)}
          <path d={`M0 ${from} H12 L36 ${to} H48`} class:sel />
          <circle cx="0" cy={from} r="2.5" class:sel />
        {/each}
      </svg>
      <div class="cards">{@render cards()}</div>
    </section>
    <div class="below">{@render children?.()}</div>
    <BottomBar
      dirty={draft.dirty}
      {saving}
      {message}
      {error}
      onSave={save}
      onRevert={() => {
        draft = revert(draft);
        message = "";
      }}
    />
  </div>
{/if}

<style>
  .empty {
    padding: var(--s-6);
    color: var(--muted);
    text-align: center;
  }
  /* The stage is fixed, what is below it fills the remaining height, and the bottom bar stays at the
     bottom. */
  .page {
    display: flex;
    flex-direction: column;
    height: 100%;
    min-height: 0;
  }
  .below {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-height: 0;
  }
  /* The picture is 100x295, and the stage is as high as the picture. */
  .stage {
    display: grid;
    flex: none;
    grid-template-columns: 100px 48px 600px;
    justify-content: center;
    align-items: start;
    padding: 0 var(--s-5) var(--s-3);
  }
  /* The leader lines end at the middles of these rows. */
  .cards {
    display: grid;
    grid-template-rows: 100px repeat(3, 54px);
    gap: 10px; /* stylelint-disable-line declaration-property-value-disallowed-list -- see above */
  }
  .cards > :global(*) {
    background: var(--card);
    border-radius: var(--r-lg);
  }
  .leader {
    display: block;
    overflow: visible;
  }
  .leader path {
    fill: none;
    stroke: var(--switch-off);
    stroke-width: 1.5;
    stroke-linejoin: round;
    stroke-linecap: round;
    transition: stroke 120ms;
  }
  .leader circle {
    fill: var(--switch-off);
    transition: fill 120ms;
  }
  .leader path.sel {
    stroke: var(--accent);
  }
  .leader circle.sel {
    fill: var(--accent);
  }
</style>
