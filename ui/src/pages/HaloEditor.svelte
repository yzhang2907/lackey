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
          <span class="n muted">{i + 1}</span>
          <input
            data-role="slot-label"
            placeholder={t("Name")}
            value={s.label}
            oninput={(e) => setLabel(i, (e.target as HTMLInputElement).value)}
          />
          <span class="act" class:muted={!s.action}>
            {s.action ? actionLabel(s.action, null, halos) : t("(empty)")}
          </span>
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
  .body {
    display: grid;
    flex: none;
    grid-template-columns: 260px 1fr;
    align-items: center;
    gap: var(--s-5);
    padding: var(--s-3) var(--s-5);
  }
  .slots {
    display: flex;
    flex-direction: column;
    gap: var(--s-1);
  }
  .slot {
    display: grid;
    grid-template-columns: 16px 1fr 1.2fr auto;
    align-items: center;
    gap: var(--s-3);
    height: var(--h-control);
    padding: 0 var(--s-1) 0 var(--s-3);
    background: var(--card);
    border-radius: var(--r-md);
    font-size: var(--fs-control);
    cursor: pointer;
  }
  .slot.on {
    box-shadow: var(--ring);
  }
  .slot .n {
    font-variant-numeric: tabular-nums;
  }
  .slot input {
    min-width: 0;
    height: var(--h-small);
    padding: 0 var(--s-2);
    border-radius: var(--r-sm);
  }
  .slot .act {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
</style>
