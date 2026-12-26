<script lang="ts">
  import { t, colon, listSep, sentenceSep } from "../lib/i18n";

  /** Bottom of every editor: what is wrong, then Delete (existing items only), Cancel and Done. */
  let {
    problems,
    blockedBy,
    deleteLabel,
    onDelete,
    onCancel,
    onDone,
  }: {
    problems: string[];
    /** What still uses the item, so that it cannot be deleted. */
    blockedBy: string[];
    deleteLabel: string;
    onDelete?: () => void;
    onCancel: () => void;
    onDone: () => void;
  } = $props();
</script>

<footer>
  {#if problems.length || blockedBy.length}
    <div class="bad" role="alert">
      {#if problems.length}<p>{problems.join(sentenceSep())}</p>{/if}
      {#if blockedBy.length}
        <p>{t("Cannot delete, referenced by")}{colon()}{blockedBy.join(listSep())}</p>
      {/if}
    </div>
  {/if}
  {#if onDelete}<button class="danger" onclick={onDelete}>{deleteLabel}</button>{/if}
  <button class="ghost" onclick={onCancel}>{t("Cancel")}</button>
  <button class="primary" onclick={onDone}>{t("Done")}</button>
</footer>

<style>
  footer {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    align-items: center;
    gap: 10px;
  }
  .bad {
    flex: 1 1 280px;
    color: var(--bad);
    font-size: 13px;
  }
  .bad p {
    margin: 0;
  }
</style>
