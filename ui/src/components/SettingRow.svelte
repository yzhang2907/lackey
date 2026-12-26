<script lang="ts">
  import type { Snippet } from "svelte";

  /** One row of a settings section: name on the left with hint and error below it, control on the right. */
  let {
    label = "",
    title,
    error = "",
    hint,
    children,
  }: {
    label?: string;
    title?: string;
    error?: string;
    hint?: string | Snippet;
    children?: Snippet;
  } = $props();
</script>

<div class="row">
  <div class="text">
    {#if label}<div class="k" {title}>{label}</div>{/if}
    {#if hint}
      <div class="h">
        {#if typeof hint === "string"}{hint}{:else}{@render hint()}{/if}
      </div>
    {/if}
    {#if error}<div class="h bad" role="alert">{error}</div>{/if}
  </div>
  {#if children}<div class="v">{@render children()}</div>{/if}
</div>

<style>
  .row {
    display: flex;
    align-items: center;
    gap: var(--s-5);
    padding: var(--s-2) 0;
  }
  .text {
    flex: 1 1 140px;
    min-width: 0;
  }
  .v {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: flex-end;
    gap: var(--s-2);
    min-height: var(--h-control);
  }
  .h {
    color: var(--muted);
    font-size: var(--fs-note);
    overflow-wrap: anywhere;
  }
  .h.bad {
    color: var(--bad);
  }
</style>
