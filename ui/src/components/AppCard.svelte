<script lang="ts">
  import type { HTMLButtonAttributes } from "svelte/elements";

  /** An app or open window to pick: its name, with the identifier below. */
  let { name, id, ...rest }: { name: string; id: string } & Omit<HTMLButtonAttributes, "id"> =
    $props();
</script>

<button {...rest}>
  <b>{name}</b>
  <small>{id}</small>
</button>

<style>
  button {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 1px;
    width: 160px;
    padding: 6px 10px;
    text-align: left;
  }
  b,
  small {
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  b {
    font-weight: 600;
  }
  small {
    color: var(--muted);
    font-size: 11px;
  }
</style>
