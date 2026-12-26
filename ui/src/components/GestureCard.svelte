<script lang="ts">
  import { t, type Key } from "../lib/i18n";
  import type { IconName } from "../lib/icons";
  import Icon from "./Icon.svelte";
  import { actionLabel } from "../model/labels";
  import { isInherited, resolvedControl, type Selection } from "../model/draft";
  import { effectiveAction, GESTURES, type Gesture, type HostKeymap } from "../model/keymap";

  /** What one control does on the selected layer. The knob's card also has its two turns. */
  let {
    map,
    selection,
    index,
    onPick,
  }: {
    map: HostKeymap;
    selection: Selection;
    index: 0 | 1 | 2 | 3;
    onPick: (index: number, gesture: Gesture) => void;
  } = $props();
  const NAMES: Record<Gesture, Key> = { press: "Press", double: "Double", long: "Long press" };
</script>

{#snippet cell(index: number, gesture: Gesture, name: string, icon?: IconName)}
  {@const { layer } = selection}
  {@const action = effectiveAction(resolvedControl(map, layer, index), gesture)}
  {@const label = actionLabel(action, null, map.halos, map.actionLibrary)}
  {@const inherited = isInherited(map, { layer, index, gesture })}
  <button
    class="bare g"
    class:turn={icon}
    class:on={selection.index === index && selection.gesture === gesture}
    onclick={() => onPick(index, gesture)}
  >
    {#if icon}<Icon name={icon} />{/if}
    <small>{name}</small>
    <span class:mark={inherited || !action} title={label}>
      {inherited ? t("Same as layer 0") : label}
    </span>
  </button>
{/snippet}

<div class="card" data-control={index}>
  {#if index === 3}
    <div class="turns">
      {@render cell(5, "press", t("Turn left"), "turn-left")}
      {@render cell(4, "press", t("Turn right"), "turn-right")}
    </div>
  {/if}
  {#each GESTURES as g}
    {@render cell(index, g, t(NAMES[g]))}
  {/each}
</div>

<style>
  .card {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: var(--s-1);
    padding: var(--s-1);
  }
  .card:has(.turns) {
    grid-template-rows: auto 1fr;
  }
  .turns {
    display: grid;
    grid-column: 1 / -1;
    grid-template-columns: 1fr 1fr;
    gap: var(--s-1);
    height: 42px; /* stylelint-disable-line declaration-property-value-disallowed-list -- leaves the row below as high as a key's row */
    padding-bottom: var(--s-1);
    border-bottom: 1px solid var(--line);
  }
  .g {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: var(--s-half);
    min-width: 0;
    padding: 0 var(--s-2);
    line-height: 1.4;
  }
  .g.turn {
    flex-direction: row;
    gap: var(--s-2);
  }
  .g.turn span {
    margin-left: var(--s-2);
  }
  .g:hover {
    background: var(--hover);
  }
  .g.on {
    box-shadow: var(--ring);
  }
  .g small,
  .g span {
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .g small,
  .g :global(.icon) {
    flex: none;
    color: var(--muted);
  }
  .g small {
    font-size: var(--fs-note);
  }
  /* On one line, both texts have the same size, so they sit at the same height. */
  .g.turn small,
  .g span {
    font-size: var(--fs-control);
  }
  .g .mark {
    color: var(--muted);
  }
</style>
