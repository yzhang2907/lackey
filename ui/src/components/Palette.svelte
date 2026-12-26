<script lang="ts">
  import { t, type Key } from "../lib/i18n";
  import KeyGrid from "./KeyGrid.svelte";
  import OutputModeSegment from "./OutputModeSegment.svelte";
  import ComboRecorder from "./ComboRecorder.svelte";
  import Icon from "./Icon.svelte";
  import { CATEGORIES, type CategoryId } from "../model/codes";
  import { CONTROL_NAMES } from "../model/labels";
  import {
    isRotation,
    LAYER_ACTIONS,
    MAX_SCROLL_NOTCHES,
    type Behavior,
    type Halo,
    type HostAction,
    type KeyEntry,
    type LayerActionKind,
    type NamedHostAction,
  } from "../model/keymap";
  import {
    assignAction,
    assignEntries,
    clearGesture,
    resolvedControl,
    setBehavior,
    setTapCount,
    setTransparent,
    type Draft,
  } from "../model/draft";

  let {
    draft = $bindable(),
    halos,
    apps,
    macros,
    mode = "gesture",
    onAction,
    excludeHalo = null,
    onEditHalo,
    onEditApp,
    onEditMacro,
    crumb,
  }: {
    draft: Draft;
    halos: Halo[];
    apps: NamedHostAction[];
    macros: NamedHostAction[];
    /** gesture: write to the selected gesture; action: only pass the chosen action to the callback (used by the halo editor). */
    mode?: "gesture" | "action";
    onAction?: (a: HostAction) => void;
    excludeHalo?: string | null;
    /** Editor entry points (null = create new); without them there are no ✎ or "add" buttons. */
    onEditHalo?: (id: string | null) => void;
    onEditApp?: (id: string | null) => void;
    onEditMacro?: (id: string | null) => void;
    crumb?: string;
  } = $props();
  const appClass = (item: NamedHostAction) =>
    "application" in item.action
      ? (item.action as { application: { _0: { bundleIdentifier: string } } }).application._0
          .bundleIdentifier
      : "";
  const actionMode = $derived(mode === "action");
  const emitEntries = (entries: KeyEntry[]) => {
    if (actionMode) onAction?.({ keyboard: { _0: entries } });
    else draft = assignEntries(draft, entries);
  };
  const emitAction = (a: HostAction) => {
    if (actionMode) onAction?.(a);
    else draft = assignAction(draft, a);
  };
  const visibleHalos = $derived(halos.filter((h) => h.id !== excludeHalo));
  let category = $state<CategoryId>("common");
  let step = $state(20);
  const sel = $derived(draft.selection);
  const control = $derived(draft.map ? resolvedControl(draft.map, sel.layer, sel.index) : null);
  const gestureName: Record<string, Key> = { press: "Press", double: "Double", long: "Long press" };
  const current = $derived<KeyEntry[] | null>(
    !control
      ? null
      : sel.gesture === "press"
        ? control.pressAction
          ? null
          : control.press
        : sel.gesture === "double"
          ? control.doublePressAction
            ? null
            : (control.doublePress ?? null)
          : control.longPressAction
            ? null
            : (control.longPress ?? null),
  );
  const rawBehavior = $derived<Behavior>(
    !control
      ? "hold"
      : sel.gesture === "press"
        ? (control.pressBehavior ?? "hold")
        : sel.gesture === "double"
          ? (control.doublePressBehavior ?? "tap")
          : (control.longPressBehavior ?? "hold"),
  );
  // Rotation cannot "hold"; Rust treats an old hold as a single tap, and the UI shows it that way.
  const behavior = $derived<Behavior>(
    isRotation(sel.index) && rawBehavior === "hold" ? "tap" : rawBehavior,
  );
  const count = $derived(
    !control
      ? 2
      : sel.gesture === "press"
        ? (control.pressTapCount ?? 2)
        : sel.gesture === "double"
          ? (control.doublePressTapCount ?? 2)
          : (control.longPressTapCount ?? 2),
  );
  const rotation = $derived(isRotation(sel.index));
  const cat = $derived(CATEGORIES.find((c) => c.id === category)!);
  const layerAllowed = $derived(!actionMode && !rotation);
  // When the selection moves to a rotation the Layer panel no longer applies; go back to Common.
  $effect(() => {
    if (!layerAllowed && category === "layer") category = "common";
  });
  // The Layer panel has one row per layer-switch type: target layer buttons + a short description. MO cannot go on a double press (same as Rust's validation).
  const LAYER_ROWS: { kind: LayerActionKind; targets: number[]; desc: Key }[] = [
    { kind: "momentaryLayer", targets: [1, 2, 3], desc: "Active while held, back on release" },
    { kind: "toggleLayer", targets: [1, 2, 3], desc: "Press to turn on, press again to turn off" },
    {
      kind: "toLayer",
      targets: [0, 1, 2, 3],
      desc: "Keeps only this layer; TO(0) returns to the base layer",
    },
    {
      kind: "oneShotLayer",
      targets: [1, 2, 3],
      desc: "Only the next key press or knob turn uses this layer",
    },
  ];
  const moBlocked = (kind: LayerActionKind) =>
    kind === "momentaryLayer" && sel.gesture === "double";
  const pointer = (dx: number, dy: number) => emitAction({ pointerMove: { _0: { dx, dy } } });
  // Fast scroll: one trigger scrolls N notches (1–10); out-of-range input is clamped.
  let notches = $state(3);
  const scroll = (dx: number, dy: number) => {
    const n = Math.min(MAX_SCROLL_NOTCHES, Math.max(1, Math.round(notches) || 1));
    emitAction({ scroll: { _0: { dx: dx * n, dy: dy * n } } });
  };

  // Whether the keycap area on the right can scroll further down: if so, show the fade at the bottom.
  let pal = $state<HTMLDivElement | null>(null);
  let more = $state(false);
  const updateMore = () => {
    if (pal) more = pal.scrollHeight - pal.scrollTop - pal.clientHeight > 4;
  };
  $effect(() => {
    void category;
    void draft.selection;
    const el = pal;
    if (!el) return;
    updateMore();
    const ro = typeof ResizeObserver !== "undefined" ? new ResizeObserver(updateMore) : null;
    ro?.observe(el);
    return () => ro?.disconnect();
  });
</script>

<section class="panel">
  <nav class="cats">
    {#each CATEGORIES as c, i}
      {#if i === 5}<hr />{/if}
      {#if !(c.id === "layer" && actionMode)}
        <button
          class:on={category === c.id}
          disabled={c.id === "layer" && !layerAllowed}
          onclick={() => (category = c.id)}
        >
          <Icon name={c.id} size={15} />{t(c.name)}
        </button>
      {/if}
    {/each}
  </nav>
  <div class="palwrap">
    <div class="pal" bind:this={pal} onscroll={updateMore}>
      <div class="head">
        <span class="crumb">
          {actionMode
            ? (crumb ?? "")
            : `${t(CONTROL_NAMES[sel.index] ?? "")} › ${t(gestureName[sel.gesture] ?? "")}`}
        </span>
        {#if !actionMode}<span class="quick">
            {#if sel.layer !== 0}<button
                class="ghost"
                onclick={() => (draft = setTransparent(draft))}
              >
                {t("Transparent")}
              </button>{/if}<button class="ghost" onclick={() => (draft = clearGesture(draft))}>
              {t("Clear")}
            </button>
          </span>{/if}
        {#if !actionMode}<div class="mode">
            <OutputModeSegment
              {behavior}
              {count}
              allowHold={!rotation && sel.gesture !== "double"}
              allowToggle={!rotation}
              onBehavior={(b) => (draft = setBehavior(draft, b))}
              onCount={(n) => (draft = setTapCount(draft, n))}
            />
          </div>{/if}
      </div>
      {#if cat.keycaps}
        <KeyGrid keycaps={cat.keycaps} current={actionMode ? null : current} onPick={emitEntries} />
        {#if category === "mouse"}
          <div class="cards scroll">
            <span class="muted">{t("Fast scroll")}</span>
            <button onclick={() => scroll(0, -1)}>↑</button><button onclick={() => scroll(0, 1)}>
              ↓
            </button>
            <button onclick={() => scroll(-1, 0)}>←</button><button onclick={() => scroll(1, 0)}>
              →
            </button>
            <label>
              {t("Notches per trigger")}
              <input
                type="number"
                data-role="scroll-notches"
                min="1"
                max={MAX_SCROLL_NOTCHES}
                bind:value={notches}
              />
            </label>
          </div>
        {/if}
      {:else if category === "layer"}
        <div class="layers">
          {#each LAYER_ROWS as row}
            <div class="lrow">
              <div class="lbtns">
                {#each row.targets as l}<button
                    disabled={moBlocked(row.kind)}
                    title={moBlocked(row.kind) ? t("MO cannot go on a double press") : undefined}
                    onclick={() =>
                      (draft = assignAction(draft, { [row.kind]: { _0: l } } as HostAction))}
                  >
                    {LAYER_ACTIONS[row.kind]}({l})
                  </button>{/each}
              </div>
              <span class="muted">{t(row.desc)}</span>
            </div>
          {/each}
        </div>
      {:else if category === "pointer"}
        <div class="cards">
          <button onclick={() => pointer(0, -step)}>↑</button><button
            onclick={() => pointer(0, step)}
          >
            ↓
          </button>
          <button onclick={() => pointer(-step, 0)}>←</button><button
            onclick={() => pointer(step, 0)}
          >
            →
          </button>
          <label>
            {t("Pointer step")} <input type="number" min="1" max="1000" bind:value={step} />
            {t("px")}
          </label>
        </div>
      {:else if category === "halo"}
        <div class="cards">
          {#each visibleHalos as h (h.id)}
            <div class="item halo">
              <button class="pick" onclick={() => emitAction({ halo: { _0: h.id } })}>
                {h.name}
              </button>
              {#if onEditHalo}<button
                  class="edit"
                  data-edit-halo={h.id}
                  title={t("Edit halo")}
                  aria-label={t("Edit halo")}
                  onclick={() => onEditHalo?.(h.id)}
                >
                  <Icon name="edit" size={14} />
                </button>{/if}
            </div>
          {/each}
          {#if onEditHalo}<button class="item new" onclick={() => onEditHalo?.(null)}>
              <span><Icon name="plus" size={14} /> {t("New halo")}</span>
            </button>{/if}
        </div>
      {:else if category === "combo"}
        <ComboRecorder onAssign={emitEntries} />
      {:else if category === "app" || category === "macro"}
        {@const items = category === "app" ? apps : macros}
        {@const edit = category === "app" ? onEditApp : onEditMacro}
        {@const newLabel = category === "app" ? t("Add app") : t("New macro")}
        <div class="cards">
          {#each items as item (item.id)}
            <div class="item lib">
              <button
                class="pick"
                title={category === "app" ? appClass(item) : undefined}
                onclick={() =>
                  actionMode
                    ? emitAction(item.action)
                    : (draft = assignAction(draft, { library: { _0: item.id } }))}
              >
                {item.name}
              </button>
              {#if edit}<button
                  class="edit"
                  data-edit-app={category === "app" ? item.id : undefined}
                  data-edit-macro={category === "macro" ? item.id : undefined}
                  title={t("Edit")}
                  aria-label={t("Edit")}
                  onclick={() => edit?.(item.id)}
                >
                  <Icon name="edit" size={14} />
                </button>{/if}
            </div>
          {/each}
          {#if edit}<button
              class="item new"
              data-role={category === "app" ? "new-app" : "new-macro"}
              onclick={() => edit?.(null)}
            >
              <span><Icon name="plus" size={14} /> {newLabel}</span>
            </button>{/if}
          {#if !items.length && !edit}<span class="muted">{t("Nothing here yet")}</span>{/if}
        </div>
      {/if}
    </div>
    {#if more}<div class="more" aria-hidden="true"></div>{/if}
  </div>
</section>

<style>
  .panel {
    display: grid;
    grid-template-columns: 150px 1fr;
    border-top: 1px solid var(--line);
    min-height: 200px;
  }
  /* The categories on the left and the keycaps on the right scroll separately. */
  .cats {
    padding: 8px 6px;
    display: flex;
    flex-direction: column;
    gap: 1px;
    border-right: 1px solid var(--line);
    background: var(--surface);
    overflow-y: auto;
    min-height: 0;
    scrollbar-width: thin;
    scrollbar-color: transparent transparent;
    scrollbar-gutter: stable;
  }
  .cats:hover {
    scrollbar-color: var(--line-strong) transparent;
  }
  .palwrap {
    position: relative;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }
  .pal {
    overflow-y: auto;
    min-height: 0;
    flex: 1;
  }
  .more {
    position: absolute;
    left: 0;
    right: 0;
    bottom: 0;
    height: 28px;
    pointer-events: none;
    background: linear-gradient(to bottom, transparent, var(--bg));
  }
  .cats button {
    text-align: left;
    background: none;
    padding: 3px 8px;
    color: var(--text-2);
    border-radius: var(--r-sm);
    font-size: 13px;
    display: flex;
    align-items: center;
    gap: 8px;
    line-height: 1.3;
  }
  /* Icons are inline SVG and stay out of textContent (tests and accessible names go by the text). */
  .cats button :global(.icon) {
    color: var(--muted);
  }
  .cats button:hover {
    background: var(--card);
  }
  .cats button.on :global(.icon) {
    color: var(--accent);
  }
  .cats button.on {
    background: var(--card-on);
    color: var(--text);
  }
  .cats hr {
    border: 0;
    border-top: 1px solid var(--line);
    margin: 3px 0;
    width: 100%;
  }
  .pal {
    padding: 14px 18px;
  }
  .head {
    display: flex;
    align-items: center;
    gap: 10px;
    margin-bottom: 12px;
  }
  .crumb {
    font-size: 14px;
    font-weight: 600;
  }
  .quick {
    display: inline-flex;
    gap: 2px;
  }
  .quick button {
    padding: 2px 8px;
    color: var(--muted);
    font-size: 13px;
  }
  .mode {
    margin-left: auto;
  }
  .cards {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
    align-items: center;
  }
  .cards button {
    min-width: 86px;
    height: 44px;
  }
  .cards .item {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 2px;
    width: 150px;
    height: 60px;
  }
  .cards .item.halo,
  .cards .item.lib {
    flex-direction: row;
    align-items: stretch;
    padding: 0;
    gap: 0;
    overflow: hidden;
  }
  .cards .item.halo .pick,
  .cards .item.lib .pick {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 2px;
    border-radius: 0;
    min-width: 0;
    height: 100%;
  }
  .cards .item.halo .edit,
  .cards .item.lib .edit {
    width: 32px;
    min-width: 0;
    height: 100%;
    border-radius: 0;
    background: var(--card-on);
    padding: 0;
  }
  .cards .item.lib {
    height: auto;
    min-height: 60px;
  }
  .cards .item.lib .edit {
    height: auto;
    align-self: stretch;
  }
  .cards .item.lib .pick {
    padding: 6px 10px;
  }
  .cards .item.new {
    border: 1px dashed var(--muted);
    background: transparent;
    color: var(--muted);
    justify-content: center;
  }
  .cards.scroll {
    margin-top: 16px;
    padding-top: 12px;
    border-top: 1px solid var(--line);
  }
  .cards.scroll input {
    width: 56px;
  }
  .layers {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .lrow {
    display: flex;
    align-items: center;
    gap: 8px 16px;
    flex-wrap: wrap;
  }
  /* Width set by TO's four buttons, so the descriptions of the four rows line up. */
  .lbtns {
    display: flex;
    gap: 8px;
    width: 312px;
    flex: none;
  }
  .lbtns button {
    width: 72px;
    height: 40px;
    font-family: var(--mono);
  }
  .muted {
    color: var(--muted);
    font-size: 13px;
  }
</style>
