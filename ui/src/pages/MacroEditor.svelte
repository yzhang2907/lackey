<script lang="ts">
  import { t } from "../lib/i18n";
  import { openWindows, windowName } from "../lib/windows.svelte";
  import type { WindowInfo } from "../lib/tauri";
  import AppCard from "../components/AppCard.svelte";
  import ComboRecorder from "../components/ComboRecorder.svelte";
  import EditorPage from "../components/EditorPage.svelte";
  import Icon from "../components/Icon.svelte";
  import ReorderButtons from "../components/ReorderButtons.svelte";
  import {
    stepLabel,
    stepKind,
    macroProblems,
    moveStep,
    removeStep,
    insertStep,
  } from "../model/macro";
  import {
    deleteLibraryItem,
    findLibraryItem,
    saveLibraryItem,
    libraryItems,
    type Draft,
  } from "../model/draft";
  import type { MacroStep, NamedHostAction, ApplicationTarget, KeyEntry } from "../model/keymap";

  /** Create / edit a macro in the library: step list on the left, add combos / apps / waits on the right. Written back to the draft in one go on save. */
  let {
    draft = $bindable(),
    itemId,
    onClose,
  }: { draft: Draft; itemId: string | null; onClose: (savedId: string | null) => void } = $props();
  // svelte-ignore state_referenced_locally
  const existing = findLibraryItem(draft, itemId);
  const initialSteps: MacroStep[] =
    existing && "macro" in existing.action
      ? JSON.parse(JSON.stringify((existing.action as { macro: { _0: MacroStep[] } }).macro._0))
      : [];
  let name = $state(existing?.name ?? "");
  let steps = $state<MacroStep[]>(initialSteps);
  let selected = $state<number | null>(null);
  let delay = $state(0.3);
  const windows = openWindows();
  let problems = $state<string[]>([]);
  let blockedBy = $state<string[]>([]);
  const apps = $derived(draft.map ? libraryItems(draft.map, "application") : []);
  const ICON: Record<string, string> = { keyboard: "keyboard", application: "app", delay: "clock" };
  const appClass = (a: NamedHostAction) =>
    (a.action as { application: { _0: ApplicationTarget } }).application._0.bundleIdentifier;

  /** Insert a new step after the selected one (at the end if none is selected), and select it. */
  function add(step: MacroStep) {
    const at = selected === null ? steps.length : selected + 1;
    steps = insertStep(steps, at, step);
    selected = at;
    problems = [];
  }
  // Macro steps cannot reference the library, so copy the app's contents in.
  const addApp = (a: NamedHostAction) =>
    add({
      application: {
        _0: JSON.parse(
          JSON.stringify((a.action as { application: { _0: ApplicationTarget } }).application._0),
        ),
      },
    });
  const addWindow = (w: WindowInfo) =>
    add({
      application: {
        _0: {
          bundleIdentifier: w.class,
          path: w.exe,
          name: windowName(w, 200),
        },
      },
    });
  const addKeys = (entries: KeyEntry[]) => add({ keyboard: { _0: entries } });
  function save() {
    problems = macroProblems(name, steps);
    if (problems.length) return;
    const saved = saveLibraryItem(draft, existing, "macro", name, { macro: { _0: steps } });
    if (!saved) {
      problems = [t("At most 16 macros")];
      return;
    }
    draft = saved.draft;
    onClose(saved.id);
  }
  function remove() {
    if (!existing) return;
    const r = deleteLibraryItem(draft, existing.id);
    if (r.blockedBy.length) {
      blockedBy = r.blockedBy;
      return;
    }
    draft = r.draft;
    onClose(null);
  }
</script>

<EditorPage
  title={existing ? t("Edit macro") : t("New macro")}
  bind:name
  nameLabel={t("Macro name")}
  nameRole="macro-name"
  {problems}
  {blockedBy}
  deleteLabel={t("Delete macro")}
  onDelete={existing ? remove : undefined}
  onCancel={() => onClose(null)}
  onDone={save}
>
  <section class="body">
    <div class="steps">
      <h4>{t("Steps")}</h4>
      <ol>
        {#each steps as s, i}
          <li class="reorder-row" data-step={i} class:on={i === selected}>
            <button class="row" onclick={() => (selected = i)}>
              <span class="n">{i + 1}</span><span class="ic">
                <Icon name={ICON[stepKind(s)] ?? "macro"} size={14} />
              </span><span class="lbl">{stepLabel(s)}</span>
            </button>
            <ReorderButtons
              index={i}
              count={steps.length}
              role="step"
              removeRole="step-remove"
              removeLabel={t("Delete")}
              onMove={(delta) => {
                steps = moveStep(steps, i, delta);
                selected = i + delta;
              }}
              onRemove={() => {
                steps = removeStep(steps, i);
                selected = null;
              }}
            />
          </li>
        {/each}
      </ol>
      {#if !steps.length}<p class="muted">{t("Add steps on the right")}</p>{/if}
    </div>
    <div class="adders">
      <h4>{t("Combo")}</h4>
      <div title={t("Keys pressed on the device are recorded too")}>
        <ComboRecorder assignLabel={t("Add as step")} onAssign={addKeys} />
      </div>
      <h4>{t("App")}</h4>
      <div class="cards">
        {#each apps as a (a.id)}
          <AppCard name={a.name} id={appClass(a)} data-add-app={a.id} onclick={() => addApp(a)} />
        {/each}
        {#each windows.list as w (w.class)}
          <AppCard
            name={w.title || w.class}
            id={w.class}
            data-add-window={w.class}
            onclick={() => addWindow(w)}
          />
        {/each}
        {#if windows.error}<span class="muted">{windows.error}</span>{/if}
      </div>
      <h4>{t("Wait")}</h4>
      <div class="delay">
        <input
          type="number"
          data-role="delay-seconds"
          min="0.05"
          max="10"
          step="0.05"
          bind:value={delay}
        />
        {t("s")}
        <button data-role="add-delay" onclick={() => add({ delay: { _0: Number(delay) } })}>
          {t("Add wait")}
        </button>
      </div>
    </div>
  </section>
</EditorPage>

<style>
  .body {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 24px;
    padding: 16px 22px;
    align-items: start;
    flex: 1;
  }
  ol {
    list-style: none;
    margin: 8px 0 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  li {
    display: flex;
    align-items: center;
    gap: 6px;
    background: var(--card);
    border-radius: var(--r-md);
    padding: 4px 8px 4px 4px;
    border: 1px solid transparent;
  }
  li.on {
    border-color: var(--accent);
  }
  .row {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 10px;
    background: none;
    text-align: left;
  }
  .n {
    color: var(--muted);
    font-family: var(--mono);
    width: 22px;
  }
  .ic {
    width: 20px;
    text-align: center;
    color: var(--muted);
  }
  .lbl {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  h4 {
    margin: 14px 0 6px;
    font-size: 13px;
    color: var(--muted);
  }
  h4:first-child {
    margin-top: 0;
  }
  .cards {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
  .delay {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .delay input {
    width: 90px;
  }
  .muted {
    color: var(--muted);
    font-size: 13px;
  }
</style>
