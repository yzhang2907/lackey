<script lang="ts">
  import { t } from "../lib/i18n";
  import Icon from "./Icon.svelte";
  let {
    index,
    label,
    selected,
    onPick,
  }: { index: 4 | 5; label: string; selected: boolean; onPick: () => void } = $props();
  const title = $derived(index === 4 ? t("Turn right") : t("Turn left"));
</script>

<button class="bare knob" class:on={selected} onclick={onPick}>
  {#if index === 5}<Icon name="turn-left" size={20} />{/if}
  <span><small>{title}</small>{label}</span>
  {#if index === 4}<Icon name="turn-right" size={20} />{/if}
</button>

<style>
  /* 48px high: the leader line meets its middle. */
  .knob {
    display: flex;
    align-items: center;
    gap: var(--s-3);
    height: 100%;
    padding: 0 var(--s-4);
    background: var(--card);
    border-radius: var(--r-lg);
    font-size: var(--fs-control);
    line-height: 1.4;
    text-align: left;
  }
  .knob:hover {
    background: var(--control);
  }
  .knob.on {
    box-shadow: var(--ring);
  }
  .knob small {
    display: block;
    color: var(--muted);
    font-size: var(--fs-note);
  }
</style>
