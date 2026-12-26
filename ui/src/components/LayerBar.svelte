<script lang="ts">
  import type { Snippet } from "svelte";
  import { t } from "../lib/i18n";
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
</script>

<div class="bar">
  <span class="muted">{t("Layer")}</span>
  <div class="seg">
    {#each [0, 1, 2, 3] as l}<button
        class:on={layer === l}
        class:held={active.includes(l)}
        onclick={() => onSelect(l)}
      >
        {l}{#if active.includes(l)}<i class="live" title={t("Active layer")}></i>{/if}
      </button>{/each}
  </div>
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
  .seg {
    display: inline-flex;
    background: var(--card);
    border-radius: var(--r-md);
    padding: 3px;
    gap: 2px;
  }
  .seg button {
    padding: 5px 14px;
    background: none;
    font-family: var(--mono);
    position: relative;
  }
  .seg button:hover {
    background: var(--card-on);
  }
  .seg button.on {
    background: var(--card-on);
    color: var(--accent-ink);
  }
  /* Active layers (held MO, locked TG / TO, one-shot OSL): the number turns green with a small dot at the top right; absolutely positioned, so the button width does not change. */
  .seg button.held {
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
