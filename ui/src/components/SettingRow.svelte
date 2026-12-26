<script lang="ts">
  import type { Snippet } from "svelte";

  /** One row of a settings card: name on the left, control next to it, error or hint on the right. */
  let {
    label = "",
    title,
    error = "",
    hint,
    children,
  }: {
    label?: string | Snippet;
    title?: string;
    error?: string;
    /** Hidden while there is an error. */
    hint?: Snippet;
    children?: Snippet;
  } = $props();
</script>

<div class="row">
  <span class="k" {title}>
    {#if typeof label === "string"}{label}{:else}{@render label()}{/if}
  </span>
  <span class="v">{@render children?.()}</span>
  {#if error}<span class="h bad">{error}</span>
  {:else if hint}<span class="h">{@render hint()}</span>{/if}
</div>

<style>
  .row {
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 6px 0;
  }
  .k {
    width: 140px;
    flex: none;
    color: var(--text-2);
  }
  .v {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 10px;
    flex: 1;
  }
  /* The hint takes at most about half the width and may wrap; it must not squash the control. */
  .h {
    color: var(--muted);
    font-size: 12px;
    max-width: 45%;
    text-align: right;
    overflow-wrap: anywhere;
  }
  .h.bad {
    color: var(--bad);
  }
</style>
