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
    ...(allowHold
      ? [
          {
            value: "hold" as const,
            label: t("Hold"),
            title: t("Held for as long as you hold the button"),
          },
        ]
      : []),
    ...(allowToggle
      ? [
          {
            value: "toggle" as const,
            label: t("Toggle hold"),
            title: t("Held until you press the button again"),
          },
        ]
      : []),
    {
      value: "tap" as const,
      label: t("Tap once"),
      title: t("Pressed once, however long you hold the button"),
    },
    { value: "burst" as const, label: t("Burst"), title: t("Pressed several times in a row") },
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
        {t("x")}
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
