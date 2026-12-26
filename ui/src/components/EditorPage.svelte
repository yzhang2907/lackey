<script lang="ts">
  import type { ComponentProps, Snippet } from "svelte";
  import { t } from "../lib/i18n";
  import EditorFooter from "./EditorFooter.svelte";
  import Icon from "./Icon.svelte";

  /** Full-page editor: back button, title and name at the top, buttons at the bottom, the content scrolls between them. */
  let {
    title,
    name = $bindable(),
    nameLabel,
    nameRole,
    children,
    ...footer
  }: {
    title: string;
    name: string;
    nameLabel: string;
    nameRole: string;
    children: Snippet;
  } & ComponentProps<typeof EditorFooter> = $props();
</script>

<div class="page">
  <header>
    <button
      class="ghost square back"
      onclick={footer.onCancel}
      title={t("Back")}
      aria-label={t("Back")}
    >
      <Icon name="back" size={18} />
    </button>
    <h2>{title}</h2>
    <input data-role={nameRole} placeholder={nameLabel} aria-label={nameLabel} bind:value={name} />
  </header>
  <div class="content">{@render children()}</div>
  <div class="bottom"><EditorFooter {...footer} /></div>
</div>

<style>
  .page {
    display: flex;
    flex-direction: column;
    height: 100%;
    min-height: 0;
  }
  header {
    display: flex;
    flex: none;
    align-items: center;
    gap: var(--s-3);
    height: var(--h-bar);
    padding: 0 var(--s-5);
    border-bottom: 1px solid var(--line);
  }
  header input {
    flex: 0 0 260px;
  }
  /* The arrow, not its hover area, lines up with the page edge. */
  .back {
    margin-left: calc(-1 * var(--s-2));
  }
  .content {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-height: 0;
    overflow: auto;
  }
  .bottom {
    flex: none;
    padding: var(--s-3) var(--s-5);
    border-top: 1px solid var(--line);
  }
</style>
