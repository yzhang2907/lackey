<script lang="ts">
  import { t } from "../lib/i18n";
  import EditorPage from "../components/EditorPage.svelte";
  import ReorderButtons from "../components/ReorderButtons.svelte";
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
  let blockedBy = $state<string[]>([]);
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
      blockedBy = r.blockedBy;
      return;
    }
    draft = r.draft;
    onClose(null);
  }
</script>

<EditorPage
  title={existing ? t("Edit halo") : t("New halo")}
  bind:name
  nameLabel={t("Halo name")}
  nameRole="halo-name"
  {problems}
  {blockedBy}
  deleteLabel={t("Delete halo")}
  onDelete={existing ? remove : undefined}
  onCancel={() => onClose(null)}
  onDone={save}
>
  <section class="body">
    <RingPreview {slots} {selected} onPick={(i) => (selected = i)} />
    <div class="slots">
      {#each slots as s, i}
        <div
          class="slot reorder-row"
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
          <ReorderButtons
            index={i}
            count={slots.length}
            role="slot"
            removeRole="slot-clear"
            removeLabel={t("Clear")}
            removeDisabled={!s.action && !s.label}
            onMove={(delta) => {
              slots = moveSlot(slots, i, delta);
              selected = i + delta;
            }}
            onRemove={() => (slots = clearSlot(slots, i))}
          />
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
</EditorPage>

<style>
  /* The keycode palette fills what is left below and scrolls by itself (as on the Keymap page). */
  .body ~ :global(.panel) {
    flex: 1;
    min-height: 240px;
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
</style>
