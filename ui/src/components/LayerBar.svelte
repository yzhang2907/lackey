<script lang="ts">
  import type { Snippet } from "svelte";
  import { t } from "../lib/i18n";
  import Segmented from "./Segmented.svelte";
  let {
    layer,
    onSelect,
    right,
    active = [],
  }: {
    layer: number;
    onSelect: (l: number) => void;
    right?: Snippet;
    active?: number[];
  } = $props();
  const LAYERS = [0, 1, 2, 3].map((l) => ({ value: l, label: String(l) }));
</script>

<div class="bar">
  <span class="muted">{t("Layer")}</span>
  <Segmented options={LAYERS} value={layer} {onSelect}>
    {#snippet item({ value, label })}
      <span class="n" class:held={active.includes(value)}>{label}</span>
      {#if active.includes(value)}<i class="live" title={t("Active layer")}></i>{/if}
    {/snippet}
  </Segmented>
  <div class="right">{@render right?.()}</div>
</div>

<style>
  .bar {
    display: flex;
    flex: none;
    align-items: center;
    gap: var(--s-3);
    padding: var(--s-2) var(--s-5);
  }
  .bar > .muted {
    font-size: var(--fs-control);
  }
  .n {
    padding: 0 var(--s-half);
    font-variant-numeric: tabular-nums;
  }
  /* Active layers (held, turned on, or on for the next press): the number turns green with a small dot at
     the top right; absolutely positioned, so the button width does not change. */
  .held {
    color: var(--ok);
  }
  .live {
    position: absolute;
    top: 4px;
    right: 4px;
    width: 5px;
    height: 5px; /* stylelint-disable-line declaration-property-value-disallowed-list -- a dot */
    border-radius: 50%;
    background: var(--ok);
  }
  .right {
    margin-left: auto;
  }
</style>
