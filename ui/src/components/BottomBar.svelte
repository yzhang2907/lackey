<script lang="ts">
  import { t } from "../lib/i18n";
  let {
    dirty,
    saving,
    message,
    error,
    onSave,
    onRevert,
  }: {
    dirty: boolean;
    saving: boolean;
    message: string;
    error: boolean;
    onSave: () => void;
    onRevert: () => void;
  } = $props();
</script>

<footer>
  <span class="msg" class:error>{message}</span>
  <button disabled={!dirty || saving} onclick={onRevert}>{t("Discard changes")}</button>
  <button class="primary" disabled={!dirty || saving} onclick={onSave}>{t("Save locally")}</button>
</footer>

<style>
  footer {
    display: flex;
    flex: none;
    align-items: center;
    gap: var(--s-2);
    height: var(--h-bar);
    padding: 0 var(--s-5);
    border-top: 1px solid var(--line);
  }
  .msg {
    margin-right: auto;
    color: var(--muted);
    font-size: var(--fs-control);
  }
  .msg.error {
    color: var(--bad);
  }
</style>
