<script lang="ts">
  import type { Snippet } from "svelte";
  import { modal } from "../lib/modal";

  /** A titled dialog over the page; Escape and a click outside close it. */
  let {
    title,
    small = false,
    onClose,
    children,
  }: {
    title: string;
    /** For a question of a sentence or two. */
    small?: boolean;
    onClose: () => void;
    children: Snippet;
  } = $props();
</script>

<div
  class="backdrop"
  role="presentation"
  onmousedown={(e) => {
    if (e.target === e.currentTarget) onClose();
  }}
>
  <div
    class="dialog"
    class:small
    role="dialog"
    aria-modal="true"
    aria-label={title}
    use:modal={() => onClose()}
  >
    <h3>{title}</h3>
    {@render children()}
  </div>
</div>

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    z-index: 50;
    display: flex;
    align-items: center;
    justify-content: center;
    background: var(--scrim);
  }
  .dialog {
    display: flex;
    flex-direction: column;
    gap: var(--s-3);
    width: 576px;
    max-width: calc(100vw - 2 * var(--s-5));
    padding: var(--s-5);
    background: var(--popover);
    border-radius: var(--r-lg);
    box-shadow: var(--shadow-pop);
  }
  .small {
    width: 420px;
  }
  h3 {
    margin-bottom: var(--s-1);
  }
</style>
