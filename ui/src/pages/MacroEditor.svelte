<script lang="ts">
  import { clone } from "../lib/clone";
  import { t } from "../lib/i18n";
  import { openWindows, windowName } from "../lib/windows.svelte";
  import type { WindowInfo } from "../lib/tauri";
  import AppCard from "../components/AppCard.svelte";
  import ComboRecorder from "../components/ComboRecorder.svelte";
  import EditorPage from "../components/EditorPage.svelte";
  import type { IconName } from "../lib/icons";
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
  import { appIdOf, type KeyEntry, type MacroStep, type NamedHostAction } from "../model/keymap";

  /** Create / edit a macro in the library: step list on the left, add combos / apps / waits on the right. Written back to the draft in one go on save. */
  let {
    draft = $bindable(),
    itemId,
    onClose,
  }: { draft: Draft; itemId: string | null; onClose: (savedId: string | null) => void } = $props();
  // svelte-ignore state_referenced_locally
  const existing = findLibraryItem(draft, itemId);
  const initialSteps: MacroStep[] =
    existing && "macro" in existing.action ? clone(existing.action.macro._0) : [];
  let name = $state(existing?.name ?? "");
  let steps = $state<MacroStep[]>(initialSteps);
  let selected = $state<number | null>(null);
  let delay = $state(0.3);
  const windows = openWindows();
  let problems = $state<string[]>([]);
  let blockedBy = $state<string[]>([]);
  const apps = $derived(draft.map ? libraryItems(draft.map, "application") : []);
  const ICON: Record<string, IconName> = {
    keyboard: "keyboard",
    application: "app",
    delay: "clock",
  };

  /** Insert a new step after the selected one (at the end if none is selected), and select it. */
  function add(step: MacroStep) {
    const at = selected === null ? steps.length : selected + 1;
    steps = insertStep(steps, at, step);
    selected = at;
    problems = [];
  }
  // Macro steps cannot reference the library, so copy the app's contents in.
  const addApp = ({ action }: NamedHostAction) => {
    if ("application" in action) add({ application: clone(action.application) });
  };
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
      problems = [t("You can have at most 16 macros")];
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
      <h3>{t("Steps")}</h3>
      <ol>
        {#each steps as s, i}
          <li class="reorder-row" data-step={i} class:on={i === selected}>
            <button class="bare row" onclick={() => (selected = i)}>
              <span class="n muted">{i + 1}</span><span class="muted">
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
      <div title={t("Keys pressed on the device are recorded too")}>
        <h3>{t("Combo")}</h3>
        <ComboRecorder assignLabel={t("Add as step")} onAssign={addKeys} />
      </div>
      <div>
        <h3>{t("App")}</h3>
        <div class="cards">
          {#each apps as a (a.id)}
            <AppCard name={a.name} id={appIdOf(a)} data-add-app={a.id} onclick={() => addApp(a)} />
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
      </div>
      <div>
        <h3>{t("Wait")}</h3>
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
    </div>
  </section>
</EditorPage>

<style>
  .body {
    display: grid;
    flex: 1;
    grid-template-columns: 1fr 1fr;
    align-items: start;
    gap: var(--s-6);
    padding: var(--s-5);
  }
  .adders {
    display: flex;
    flex-direction: column;
    gap: var(--s-5);
  }
  h3 {
    margin-bottom: var(--s-2);
    font-size: var(--fs-body);
  }
  ol {
    display: flex;
    flex-direction: column;
    gap: var(--s-1);
    margin: 0;
    padding: 0;
    list-style: none;
  }
  li {
    display: flex;
    align-items: center;
    height: var(--h-tile);
    padding-right: var(--s-2);
    background: var(--card);
    border-radius: var(--r-md);
  }
  li.on {
    box-shadow: var(--ring);
  }
  .row {
    display: flex;
    flex: 1;
    align-items: center;
    align-self: stretch;
    gap: var(--s-3);
    min-width: 0;
    padding: 0 var(--s-3);
    font-size: var(--fs-control);
    text-align: left;
  }
  .n {
    min-width: 2ch;
    font-variant-numeric: tabular-nums;
  }
  .lbl {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .cards,
  .delay {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--s-2);
    font-size: var(--fs-control);
  }
  .delay input {
    width: 88px;
  }
  p {
    font-size: var(--fs-control);
  }
</style>
