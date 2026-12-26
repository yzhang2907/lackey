<script lang="ts">
  import { t } from "../lib/i18n";
  import Dialog from "./Dialog.svelte";

  /** Asks before something is replaced. */
  let {
    title,
    text,
    action,
    onConfirm,
    onCancel,
  }: {
    title: string;
    text: string;
    /** The name of the button that goes ahead. */
    action: string;
    onConfirm: () => void;
    onCancel: () => void;
  } = $props();
</script>

<Dialog {title} small onClose={onCancel}>
  <p>{text}</p>
  <div class="actions">
    <button class="ghost" onclick={onCancel}>{t("Cancel")}</button>
    <button class="primary" data-role="confirm" onclick={onConfirm}>{action}</button>
  </div>
</Dialog>

<style>
  p {
    color: var(--text-2);
  }
  .actions {
    display: flex;
    justify-content: flex-end;
    gap: var(--s-2);
    margin-top: var(--s-2);
  }
</style>
