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
  <button class="bare pick" title={title ?? name} onclick={onPick}>{name}</button>
  {#if onEdit}
    <button
      class="ghost small square edit"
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
  /* One key tile holding two buttons. */
  .item {
    display: flex;
    align-items: center;
    width: var(--w-item);
    height: var(--h-tile);
    padding-right: var(--s-1);
    border-radius: var(--r-md);
    background: var(--control);
    box-shadow: var(--cap);
  }
  .item:hover {
    background: var(--control-hover);
  }
  .pick {
    flex: 1;
    min-width: 0;
    align-self: stretch;
    padding: 0 var(--s-3);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    text-align: left;
    font-size: var(--fs-control);
  }
  .edit {
    color: var(--muted);
  }
</style>
