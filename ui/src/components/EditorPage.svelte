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
    <button class="back" onclick={footer.onCancel} title={t("Back")} aria-label={t("Back")}>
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
    align-items: center;
    gap: 14px;
    padding: 12px 22px;
    border-bottom: 1px solid var(--line);
  }
  h2 {
    margin: 0;
    font-size: 16px;
  }
  header input {
    flex: 0 0 260px;
  }
  .back {
    background: none;
    padding: 4px 8px;
  }
  .back:hover {
    background: var(--card);
  }
  .content {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    overflow: auto;
  }
  .bottom {
    padding: 12px 22px;
    border-top: 1px solid var(--line);
  }
</style>
