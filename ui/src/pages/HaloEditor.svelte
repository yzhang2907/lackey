<script lang="ts">
  import { t, colon, listSep, sentenceSep } from "../lib/i18n";
  import Icon from "../components/Icon.svelte";
  import RingPreview from "../components/RingPreview.svelte";
  import Palette from "../components/Palette.svelte";
  import { actionLabel } from "../model/labels";
  import { slotsFrom, haloFrom, haloProblems, moveSlot, clearSlot, type Slot } from "../model/halo";
  import { newHaloId, upsertHalo, deleteHalo, haloActionAllowed, type Draft } from "../model/draft";
  import type { HostAction } from "../model/keymap";

  let {
    draft = $bindable(),
    haloId,
    onClose,
  }: { draft: Draft; haloId: string | null; onClose: (savedId: string | null) => void } = $props();
  // The id and initial values are fixed when the editor opens (App remounts this component each time); after that only local state changes, written back to the draft in one go on save.
  // svelte-ignore state_referenced_locally
  const existing = haloId ? ((draft.map?.halos ?? []).find((h) => h.id === haloId) ?? null) : null;
  // svelte-ignore state_referenced_locally
  const id = haloId ?? newHaloId(draft.map!);
  let name = $state(existing?.name ?? "");
  let slots = $state<Slot[]>(slotsFrom(existing));
  let selected = $state(0);
  let problems = $state<string[]>([]);
  let blocked = $state<string[]>([]);
  const halos = $derived(draft.map?.halos ?? []);

  function pickAction(a: HostAction) {
    if (!haloActionAllowed(a, id)) {
      problems = [t("A halo option cannot use the library, a layer switch or this halo itself")];
      return;
    }
    const s = slots.map((x) => ({ ...x }));
    s[selected] = { label: s[selected]!.label, action: a };
    slots = s;
    problems = [];
  }
  function setLabel(i: number, v: string) {
    const c = slots.map((x) => ({ ...x }));
    c[i] = { ...c[i]!, label: v };
    slots = c;
  }
  function save() {
    problems = haloProblems(name, slots);
    if (problems.length) return;
    draft = upsertHalo(draft, haloFrom(id, name, slots));
    onClose(id);
  }
  function remove() {
    const r = deleteHalo(draft, id);
    if (r.blockedBy.length) {
      blocked = r.blockedBy;
      return;
    }
    draft = r.draft;
    onClose(null);
  }
</script>

<div class="page">
  <header>
    <button class="back" onclick={() => onClose(null)} title={t("Back")} aria-label={t("Back")}>
      <Icon name="back" size={18} />
    </button>
    <h2>{existing ? t("Edit halo") : t("New halo")}</h2>
    <input data-role="halo-name" placeholder={t("Halo name")} bind:value={name} />
  </header>
  <section class="body">
    <RingPreview {slots} {selected} onPick={(i) => (selected = i)} />
    <div class="slots">
      {#each slots as s, i}
        <div
          class="slot"
          class:on={i === selected}
          role="button"
          tabindex="0"
          onclick={() => (selected = i)}
          onkeydown={(e) => e.key === "Enter" && (selected = i)}
        >
          <span class="n mono">{i + 1}</span>
          <input
            data-role="slot-label"
            placeholder={t("Name")}
            value={s.label}
            oninput={(e) => setLabel(i, (e.target as HTMLInputElement).value)}
          />
          <span class="act">{s.action ? actionLabel(s.action, null, halos) : t("(empty)")}</span>
          <span class="ops">
            <button
              data-role="slot-up"
              aria-label={t("Move up")}
              title={t("Move up")}
              disabled={i === 0}
              onclick={(e) => {
                e.stopPropagation();
                slots = moveSlot(slots, i, -1);
                selected = Math.max(0, i - 1);
              }}
            >
              <Icon name="up" size={12} />
            </button>
            <button
              data-role="slot-down"
              aria-label={t("Move down")}
              title={t("Move down")}
              disabled={i === slots.length - 1}
              onclick={(e) => {
                e.stopPropagation();
                slots = moveSlot(slots, i, 1);
                selected = Math.min(slots.length - 1, i + 1);
              }}
            >
              <Icon name="down" size={12} />
            </button>
            <button
              data-role="slot-clear"
              aria-label={t("Clear")}
              title={t("Clear")}
              disabled={!s.action && !s.label}
              onclick={(e) => {
                e.stopPropagation();
                slots = clearSlot(slots, i);
              }}
            >
              <Icon name="close" size={12} />
            </button>
          </span>
        </div>
      {/each}
    </div>
  </section>
  <Palette
    bind:draft
    {halos}
    apps={(draft.map?.actionLibrary ?? []).filter((a) => "application" in a.action)}
    macros={(draft.map?.actionLibrary ?? []).filter((a) => "macro" in a.action)}
    mode="action"
    onAction={pickAction}
    excludeHalo={id}
    crumb={`${t("Slot")} ${selected + 1}`}
  />
  <footer>
    {#if problems.length}<span class="bad">{problems.join(sentenceSep())}</span>{/if}
    {#if blocked.length}<span class="bad">
        {t("Cannot delete, referenced by")}{colon()}{blocked.join(listSep())}
      </span>{/if}
    {#if existing}<button class="danger" onclick={remove}>{t("Delete halo")}</button>{/if}
    <button class="ghost" onclick={() => onClose(null)}>{t("Cancel")}</button>
    <button class="primary" onclick={save}>{t("Done")}</button>
  </footer>
</div>

<style>
  /* The upper part has a fixed height; the keycode palette fills the rest and scrolls by itself (same structure as the Keymap page). */
  .page {
    display: flex;
    flex-direction: column;
    height: 100%;
    min-height: 0;
  }
  .page > :global(.panel) {
    flex: 1;
    min-height: 240px;
  }
  header {
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 12px 22px;
    border-bottom: 1px solid var(--line);
  }
  header h2 {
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
  .mono {
    font-family: var(--mono);
  }
  .body {
    display: grid;
    grid-template-columns: 260px 1fr;
    gap: 24px;
    padding: 10px 22px 12px;
    align-items: center;
  }
  .slots {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .slot {
    display: grid;
    grid-template-columns: 24px 1fr 1.2fr auto;
    gap: 10px;
    align-items: center;
    background: var(--card);
    border-radius: var(--r-md);
    padding: 1px 10px;
    min-height: 30px;
    border: 1px solid transparent;
    cursor: pointer;
  }
  .slot.on {
    border-color: var(--accent);
  }
  .slot .n {
    color: var(--muted);
  }
  .slot input {
    background: transparent;
    border: 0;
    border-bottom: 1px solid var(--line);
    border-radius: 0;
    padding: 0 2px;
    height: 26px;
    font-size: 13px;
  }
  .slot input:focus {
    border-bottom-color: var(--accent);
    outline: none;
  }
  .slot .act {
    color: var(--text-2);
    font-size: 13px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .slot .ops {
    display: flex;
    gap: 4px;
    opacity: 0;
    transition: opacity 120ms;
  }
  .slot:hover .ops,
  .slot.on .ops,
  .slot:focus-within .ops {
    opacity: 1;
  }
  .slot .ops button {
    padding: 1px 7px;
    font-size: 12px;
  }
  footer {
    display: flex;
    justify-content: flex-end;
    align-items: center;
    gap: 10px;
    padding: 12px 22px;
    border-top: 1px solid var(--line);
    position: sticky;
    bottom: 0;
    background: var(--bg);
  }
  .bad {
    color: var(--bad);
    margin-right: auto;
    font-size: 13px;
  }
</style>
