<script lang="ts">
  import type { HTMLButtonAttributes } from "svelte/elements";

  /** An app or open window to pick: its name, with the identifier below. */
  let { name, id, ...rest }: { name: string; id: string } & Omit<HTMLButtonAttributes, "id"> =
    $props();
</script>

<button class="app" {...rest}>
  <b>{name}</b>
  <small>{id}</small>
</button>

<style>
  .app {
    flex-direction: column;
    align-items: flex-start;
    gap: 0;
    width: var(--w-item);
    height: var(--h-tile);
    text-align: left;
    line-height: 1.35;
  }
  b,
  small {
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  b {
    font-weight: 500;
  }
  small {
    color: var(--muted);
    font-size: var(--fs-note);
  }
</style>
