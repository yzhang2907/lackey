<script lang="ts">
  import { t } from "../lib/i18n";
  import type { Behavior } from "../model/keymap";
  import Icon from "./Icon.svelte";
  import Segmented from "./Segmented.svelte";
  let {
    behavior,
    count,
    allowHold,
    allowToggle,
    onBehavior,
    onCount,
  }: {
    behavior: Behavior;
    count: number;
    allowHold: boolean;
    allowToggle: boolean;
    onBehavior: (b: Behavior) => void;
    onCount: (n: number) => void;
  } = $props();
  const options = $derived([
    ...(allowHold ? [{ value: "hold" as const, label: t("Hold") }] : []),
    ...(allowToggle ? [{ value: "toggle" as const, label: t("Toggle hold") }] : []),
    { value: "tap" as const, label: t("Tap once") },
    { value: "burst" as const, label: t("Burst") },
  ]);
</script>

<Segmented {options} value={behavior} onSelect={onBehavior}>
  {#snippet extra()}
    {#if behavior === "burst"}
      <span class="count">
        <button class="ghost small square" aria-label="−" onclick={() => onCount(count - 1)}>
          <Icon name="minus" size={14} />
        </button>
        {count}
        {t("×")}
        <button class="ghost small square" aria-label="+" onclick={() => onCount(count + 1)}>
          <Icon name="plus" size={14} />
        </button>
      </span>
    {/if}
  {/snippet}
</Segmented>

<style>
  .count {
    display: inline-flex;
    align-items: center;
    gap: var(--s-1);
    padding: 0 var(--s-half);
    font-variant-numeric: tabular-nums;
  }
</style>
