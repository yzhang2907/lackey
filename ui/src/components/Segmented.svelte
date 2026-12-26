<script lang="ts" generics="V extends string | number">
  import type { Snippet } from "svelte";

  /** One option picked from a short list, shown as a row of joined buttons. */
  type Option = { value: V; label: string; title?: string };
  let {
    options,
    value,
    onSelect,
    disabled = false,
    onCard = false,
    role,
    item,
    extra,
  }: {
    options: readonly Option[];
    value: V | null | undefined;
    onSelect: (value: V) => void;
    disabled?: boolean;
    /** Set inside a card, where the usual background would not be visible. */
    onCard?: boolean;
    role?: string;
    /** Draws an option's content in place of its label. */
    item?: Snippet<[Option]>;
    /** Shown after the options, inside the same box. */
    extra?: Snippet;
  } = $props();
</script>

<span class="seg" class:onCard data-role={role}>
  {#each options as o (o.value)}
    <button
      class="opt"
      class:on={o.value === value}
      aria-pressed={o.value === value}
      data-value={o.value}
      title={o.title}
      {disabled}
      onclick={() => onSelect(o.value)}
    >
      {#if item}{@render item(o)}{:else}{o.label}{/if}
    </button>
  {/each}
  {@render extra?.()}
</span>

<style>
  .seg {
    display: inline-flex;
    align-items: center;
    flex: none;
    background: var(--card);
    border-radius: var(--r-md);
    padding: 3px;
    gap: 2px;
    font-size: 13px;
    white-space: nowrap;
  }
  .seg.onCard {
    background: var(--bg);
  }
  .opt {
    position: relative;
    background: none;
    padding: 5px 12px;
  }
  .opt:hover {
    background: var(--card-on);
  }
  .opt.on {
    background: var(--card-on);
    color: var(--accent-ink);
  }
</style>
