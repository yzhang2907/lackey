<script lang="ts">
  import type { Snippet } from "svelte";

  /** A heading above a card of SettingRows. */
  let {
    title,
    id,
    action,
    children,
  }: {
    title: string;
    id?: string;
    /** Shown at the right end of the heading. */
    action?: Snippet;
    children: Snippet;
  } = $props();
</script>

<section {id}>
  <header>
    <h2>{title}</h2>
    {@render action?.()}
  </header>
  <div class="card">{@render children()}</div>
</section>

<style>
  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    min-height: var(--h-small);
    margin-bottom: var(--s-2);
    padding: 0 var(--s-4);
  }
  /* The text of the action, not its hover area, lines up with the controls below. */
  header > :global(button) {
    margin-right: calc(-1 * var(--s-2));
  }
  .card {
    padding: var(--s-1) var(--s-4);
    background: var(--card);
    border-radius: var(--r-lg);
  }
  .card > :global(.row + .row) {
    border-top: 1px solid var(--line);
  }
</style>
