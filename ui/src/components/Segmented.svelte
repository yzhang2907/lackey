<script lang="ts" generics="V extends string | number">
  import type { Snippet } from "svelte";

  /** One option picked from a short list, shown as a row of joined buttons. */
  type Option = { value: V; label: string; title?: string; disabled?: boolean };
  let {
    options,
    value,
    onSelect,
    disabled = false,
    dense = false,
    role,
    item,
    extra,
  }: {
    options: readonly Option[];
    value: V | null | undefined;
    onSelect: (value: V) => void;
    disabled?: boolean;
    /** Narrower options, for a row that holds two of these. */
    dense?: boolean;
    role?: string;
    /** Draws an option's content in place of its label. */
    item?: Snippet<[Option]>;
    /** Shown after the options, inside the same box. */
    extra?: Snippet;
  } = $props();
</script>

<span class="seg" class:dense data-role={role}>
  {#each options as o (o.value)}
    <button
      class="bare opt"
      class:on={o.value === value}
      aria-pressed={o.value === value}
      data-value={o.value}
      title={o.title}
      disabled={disabled || o.disabled}
      onclick={() => onSelect(o.value)}
    >
      {#if item}{@render item(o)}{:else}{o.label}{/if}
    </button>
  {/each}
  {@render extra?.()}
</span>

<style>
  /* A groove as high as the other controls, with the chosen option as a raised key. */
  .seg {
    display: inline-flex;
    flex: none;
    align-items: center;
    height: var(--h-control);
    padding: var(--s-half);
    gap: var(--s-half);
    background: var(--track);
    border-radius: var(--r-md);
    font-size: var(--fs-control);
    white-space: nowrap;
  }
  .opt {
    position: relative;
    align-self: stretch;
    padding: 0 var(--s-3);
    border-radius: var(--r-sm);
    color: var(--muted);
  }
  .dense .opt {
    padding: 0 var(--s-2);
  }
  .opt:enabled:hover {
    color: var(--text);
  }
  .opt.on {
    background: var(--control);
    box-shadow: var(--cap);
    color: var(--text);
  }
</style>
