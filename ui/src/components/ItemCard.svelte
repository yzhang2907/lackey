<script lang="ts">
  import { t } from "../lib/i18n";
  import Icon from "./Icon.svelte";

  /** An app, macro or halo from the keymap: click to assign it, with an edit button at the side. */
  let {
    kind,
    id,
    name,
    title,
    editLabel = t("Edit"),
    onPick,
    onEdit,
  }: {
    kind: "app" | "macro" | "halo";
    id: string;
    name: string;
    title?: string;
    editLabel?: string;
    onPick: () => void;
    onEdit?: (id: string) => void;
  } = $props();
</script>

<div class="item">
  <button class="pick" {title} onclick={onPick}>{name}</button>
  {#if onEdit}
    <button
      class="edit"
      {...{ [`data-edit-${kind}`]: id }}
      title={editLabel}
      aria-label={editLabel}
      onclick={() => onEdit(id)}
    >
      <Icon name="edit" size={14} />
    </button>
  {/if}
</div>

<style>
  .item {
    display: flex;
    align-items: stretch;
    width: 150px;
    min-height: 60px;
    border-radius: var(--r-md);
    overflow: hidden;
  }
  .pick {
    flex: 1;
    min-width: 0;
    padding: 6px 10px;
    border-radius: 0;
    overflow-wrap: anywhere;
  }
  .edit {
    width: 32px;
    flex: none;
    padding: 0;
    border-radius: 0;
    background: var(--card-on);
  }
</style>
