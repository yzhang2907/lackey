<script lang="ts">
  import LayerBar from "../components/LayerBar.svelte";
  import DeviceView from "../components/DeviceView.svelte";
  import GestureCard from "../components/GestureCard.svelte";
  import KnobLabel from "../components/KnobLabel.svelte";
  import Palette from "../components/Palette.svelte";
  import BottomBar from "../components/BottomBar.svelte";
  import BacklightStrip from "../components/BacklightStrip.svelte";
  import AppEditor from "../components/AppEditor.svelte";
  import {
    effectiveLighting,
    hasOwnLighting,
    setLightEffect,
    setFollowBase,
    clearBaseLighting,
    libraryItems,
  } from "../model/draft";
  import { api } from "../lib/tauri";
  import { markSaved, revert } from "../model/draft";
  import { t } from "../lib/i18n";
  import type { UiSnapshot } from "../lib/tauri";
  import { actionLabel, CONTROL_NAMES } from "../model/labels";
  import { effectivePress, type Gesture } from "../model/keymap";
  import { assignAction, controlAt, resolvedControl, select, type Draft } from "../model/draft";

  let {
    draft = $bindable(),
    snapshot,
    activeLayers = [],
    onEditHalo,
    onEditMacro,
  }: {
    draft: Draft;
    snapshot: UiSnapshot | null;
    activeLayers?: number[];
    onEditHalo?: (id: string | null) => void;
    onEditMacro?: (id: string | null) => void;
  } = $props();
  // The app editor is a dialog on this page; a newly created app is assigned to the selected gesture.
  let appEditing = $state<{ id: string | null } | null>(null);
  function closeApp(savedId: string | null) {
    if (appEditing && appEditing.id === null && savedId)
      draft = assignAction(draft, { library: { _0: savedId } });
    appEditing = null;
  }
  const map = $derived(draft.map);
  const sel = $derived(draft.selection);
  const halos = $derived(map?.halos ?? []);
  const library = $derived(map?.actionLibrary ?? []);
  const ctl = (i: number) => resolvedControl(map!, sel.layer, i);
  const pick = (index: number, gesture: Gesture) => {
    draft = select(draft, { layer: sel.layer, index, gesture });
  };
  // Leader lines: start horizontally from the control on the picture, bend towards the card's height, then run horizontally into the card (mirrored left / right).
  const leader = (side: "left" | "right", from: number, to: number) =>
    side === "left" ? `M40 ${from} H30 L10 ${to} H0` : `M0 ${from} H10 L30 ${to} H40`;
  const LEFT: [number, number, number][] = [
    [5, 84, 30],
    [3, 84, 127],
    [1, 201, 211],
  ];
  const RIGHT: [number, number, number][] = [
    [4, 84, 30],
    [0, 153, 127],
    [2, 249, 211],
  ];
  const lighting = $derived(map ? effectiveLighting(map, sel.layer) : null);
  const lights = $derived(lighting?.lights ?? null);
  const _snapshot = $derived(snapshot); // for use when the layer backlight is wired up in phase 2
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

{#if !map}
  <p class="empty">{t("Disconnected")}</p>
{:else}
  <div class="keymap">
    <LayerBar
      layer={sel.layer}
      active={activeLayers}
      onSelect={(l) => {
        draft = select(draft, { ...sel, layer: l });
      }}
    >
      {#snippet right()}
        <BacklightStrip
          layer={sel.layer}
          {lighting}
          own={hasOwnLighting(map, sel.layer)}
          onEffect={(i, p) => (draft = setLightEffect(draft, i, p))}
          onFollow={(f) => (draft = setFollowBase(draft, f))}
          onClearBase={() => (draft = clearBaseLighting(draft))}
        />
      {/snippet}
    </LayerBar>
    <section class="stage">
      <div class="side left">
        <div class="knobs end">
          <KnobLabel
            index={5}
            label={actionLabel(effectivePress(ctl(5)), null, halos, library)}
            selected={sel.index === 5}
            onPick={() => pick(5, "press")}
          />
        </div>
        <div class="name">{t(CONTROL_NAMES[3])}</div>
        <GestureCard
          index={3}
          control={ctl(3)}
          selected={sel.index === 3 ? sel.gesture : null}
          {halos}
          {library}
          layer={sel.layer}
          override={controlAt(map, sel.layer, 3)}
          onPick={(g) => pick(3, g)}
        />
        <GestureCard
          index={1}
          control={ctl(1)}
          selected={sel.index === 1 ? sel.gesture : null}
          {halos}
          {library}
          layer={sel.layer}
          override={controlAt(map, sel.layer, 1)}
          onPick={(g) => pick(1, g)}
        />
      </div>
      <svg class="leader" viewBox="0 0 40 295" width="40" height="295" aria-hidden="true">
        {#each LEFT as [i, from, to]}
          <path d={leader("left", from, to)} class:sel={sel.index === i} />
          <circle cx="40" cy={from} r="2.5" class:sel={sel.index === i} />
        {/each}
      </svg>
      <DeviceView
        {lights}
        selectedIndex={sel.index < 4 ? sel.index : null}
        onPick={(i) => pick(i, "press")}
      />
      <svg class="leader" viewBox="0 0 40 295" width="40" height="295" aria-hidden="true">
        {#each RIGHT as [i, from, to]}
          <path d={leader("right", from, to)} class:sel={sel.index === i} />
          <circle cx="0" cy={from} r="2.5" class:sel={sel.index === i} />
        {/each}
      </svg>
      <div class="side right">
        <div class="knobs">
          <KnobLabel
            index={4}
            label={actionLabel(effectivePress(ctl(4)), null, halos, library)}
            selected={sel.index === 4}
            onPick={() => pick(4, "press")}
          />
        </div>
        <GestureCard
          index={0}
          control={ctl(0)}
          selected={sel.index === 0 ? sel.gesture : null}
          {halos}
          {library}
          layer={sel.layer}
          override={controlAt(map, sel.layer, 0)}
          onPick={(g) => pick(0, g)}
        />
        <GestureCard
          index={2}
          control={ctl(2)}
          selected={sel.index === 2 ? sel.gesture : null}
          {halos}
          {library}
          layer={sel.layer}
          override={controlAt(map, sel.layer, 2)}
          onPick={(g) => pick(2, g)}
        />
      </div>
    </section>
    <Palette
      bind:draft
      {halos}
      apps={libraryItems(map, "application")}
      macros={libraryItems(map, "macro")}
      {onEditHalo}
      onEditApp={(id) => (appEditing = { id })}
      {onEditMacro}
    />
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
    {#if appEditing}<AppEditor bind:draft itemId={appEditing.id} onClose={closeApp} />{/if}
  </div>
{/if}

<style>
  .empty {
    padding: 40px;
    color: var(--muted);
    text-align: center;
  }
  /* The stage is fixed, the keycode palette fills the remaining height and scrolls by itself, and the bottom bar stays at the bottom. */
  .keymap {
    display: flex;
    flex-direction: column;
    height: 100%;
    min-height: 0;
  }
  .keymap > :global(.panel) {
    flex: 1;
    min-height: 0;
  }
  /* Modelled on olanzi: the rendering is 100×295 and the stage is as high as the picture. Turn left / right are in the top row (above the knob), knob press below them;
     the three cards on the right are stacked tightly; cards that do not line up point to their control on the picture with a leader line. */
  .stage {
    display: grid;
    grid-template-columns: 1fr 40px 100px 40px 1fr;
    align-items: start;
    padding: 4px 40px 14px;
  }
  .side {
    display: flex;
    flex-direction: column;
    gap: 6px;
    height: 295px;
  }
  .knobs {
    display: flex;
    margin-top: 8px;
  }
  .knobs.end {
    justify-content: flex-end;
  }
  .left .name {
    color: var(--muted);
    font-size: 14px;
    margin-top: 12px;
  }
  .left > :global(.card:last-of-type) {
    margin-top: 6px;
  }
  /* The two cards on the right are level with the two on the left (tops at 91 / 175 px), symmetrical. */
  .right > :global(.card:nth-of-type(2)) {
    margin-top: 39px;
  } /* the first div is the rotation label row; cards start from the second */
  .leader {
    display: block;
    overflow: visible;
  }
  .leader path {
    fill: none;
    stroke: var(--line-strong);
    stroke-width: 1.5;
    stroke-linejoin: round;
    stroke-linecap: round;
    transition: stroke 120ms;
  }
  .leader circle {
    fill: var(--line-strong);
    transition: fill 120ms;
  }
  .leader path.sel {
    stroke: var(--accent);
  }
  .leader circle.sel {
    fill: var(--accent);
  }
</style>
