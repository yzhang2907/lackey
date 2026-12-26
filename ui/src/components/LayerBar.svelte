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
    align-items: center;
    gap: 14px;
    padding: 12px 22px;
  }
  .muted {
    color: var(--muted);
    font-size: 13px;
  }
  .n {
    font-family: var(--mono);
    font-size: 14px;
    padding: 0 2px;
  }
  /* Active layers (held MO, locked TG / TO, one-shot OSL): the number turns green with a small dot at the top right; absolutely positioned, so the button width does not change. */
  .held {
    color: var(--ok);
  }
  .live {
    position: absolute;
    top: 3px;
    right: 4px;
    width: 5px;
    height: 5px;
    border-radius: 50%;
    background: var(--ok);
  }
  .right {
    margin-left: auto;
  }
</style>
