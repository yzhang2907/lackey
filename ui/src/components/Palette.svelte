<script lang="ts">
  import { t, type Key } from "../lib/i18n";
  import KeyGrid from "./KeyGrid.svelte";
  import OutputModeSegment from "./OutputModeSegment.svelte";
  import ComboRecorder from "./ComboRecorder.svelte";
  import Icon from "./Icon.svelte";
  import ItemCard from "./ItemCard.svelte";
  import { CATEGORIES, type CategoryId } from "../model/codes";
  import { CONTROL_NAMES } from "../model/labels";
  import {
    appIdOf,
    isRotation,
    layerAction,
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
          class="bare"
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
        {#if !actionMode}{#if sel.layer !== 0}<button
              class="ghost small muted"
              onclick={() => (draft = setTransparent(draft))}
            >
              {t("Transparent")}
            </button>{/if}<button
            class="ghost small muted"
            onclick={() => (draft = clearGesture(draft))}
          >
            {t("Clear")}
          </button>{/if}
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
            <button class="tile" onclick={() => scroll(0, -1)}>↑</button><button
              class="tile"
              onclick={() => scroll(0, 1)}
            >
              ↓
            </button>
            <button class="tile" onclick={() => scroll(-1, 0)}>←</button><button
              class="tile"
              onclick={() => scroll(1, 0)}
            >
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
                    onclick={() => (draft = assignAction(draft, layerAction(row.kind, l)))}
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
          <button class="tile" onclick={() => pointer(0, -step)}>↑</button><button
            class="tile"
            onclick={() => pointer(0, step)}
          >
            ↓
          </button>
          <button class="tile" onclick={() => pointer(-step, 0)}>←</button><button
            class="tile"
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
            <ItemCard
              kind="halo"
              id={h.id}
              name={h.name}
              editLabel={t("Edit halo")}
              onPick={() => emitAction({ halo: { _0: h.id } })}
              onEdit={onEditHalo}
            />
          {/each}
          {#if onEditHalo}<button class="ghost new" onclick={() => onEditHalo?.(null)}>
              <Icon name="plus" size={14} />{t("New halo")}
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
            <ItemCard
              kind={category}
              id={item.id}
              name={item.name}
              title={category === "app" ? appIdOf(item) : undefined}
              onPick={() =>
                actionMode
                  ? emitAction(item.action)
                  : (draft = assignAction(draft, { library: { _0: item.id } }))}
              onEdit={edit}
            />
          {/each}
          {#if edit}<button
              class="ghost new"
              data-role={category === "app" ? "new-app" : "new-macro"}
              onclick={() => edit?.(null)}
            >
              <Icon name="plus" size={14} />{newLabel}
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
    grid-template-columns: 176px 1fr;
    min-height: 200px;
    border-top: 1px solid var(--line);
  }
  /* The categories on the left and the keycaps on the right scroll separately. */
  .cats {
    display: flex;
    flex-direction: column;
    min-height: 0;
    padding: var(--s-2) var(--s-2) var(--s-2) var(--s-4);
    overflow-y: auto;
    scrollbar-width: thin;
    scrollbar-color: transparent transparent;
  }
  .cats:hover {
    scrollbar-color: var(--switch-off) transparent;
  }
  .cats button {
    display: flex;
    flex: none;
    align-items: center;
    gap: var(--s-2);
    height: var(--h-small);
    padding: 0 var(--s-2);
    border-radius: var(--r-sm);
    color: var(--text-2);
    font-size: var(--fs-control);
    text-align: left;
  }
  /* Icons are inline SVG and stay out of textContent (tests and accessible names go by the text). */
  .cats button :global(.icon) {
    color: var(--muted);
  }
  .cats button:enabled:hover {
    background: var(--hover);
  }
  .cats button.on,
  .cats button.on:hover {
    background: var(--selected);
    color: var(--text);
  }
  .cats button.on :global(.icon) {
    color: var(--accent);
  }
  .cats hr {
    flex: none;
    width: 100%;
    margin: var(--s-1) 0;
    border: 0;
    border-top: 1px solid var(--line);
  }
  .palwrap {
    position: relative;
    display: flex;
    flex-direction: column;
    min-height: 0;
  }
  .pal {
    flex: 1;
    min-height: 0;
    padding: var(--s-3) var(--s-5) var(--s-4) var(--s-4);
    overflow-y: auto;
  }
  .more {
    position: absolute;
    left: 0;
    right: 0;
    bottom: 0;
    height: var(--h-small);
    pointer-events: none;
    background: linear-gradient(to bottom, transparent, var(--page));
  }
  .head {
    display: flex;
    align-items: center;
    gap: var(--s-2);
    min-height: var(--h-control);
    margin-bottom: var(--s-3);
  }
  .crumb {
    margin-right: var(--s-1);
    font-weight: 600;
  }
  .mode {
    margin-left: auto;
  }
  .cards {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--s-2);
    font-size: var(--fs-control);
  }
  .cards .tile {
    width: var(--h-tile);
    height: var(--h-tile);
    padding: 0;
  }
  .cards label {
    display: inline-flex;
    align-items: center;
    gap: var(--s-2);
    margin-left: var(--s-3);
  }
  .cards input {
    width: 72px;
  }
  .cards .new {
    width: var(--w-item);
    height: var(--h-tile);
    border: 1px dashed var(--muted);
    color: var(--muted);
  }
  .cards.scroll {
    margin-top: var(--s-4);
  }
  .cards.scroll .muted {
    margin-right: var(--s-1);
  }
  .layers {
    display: flex;
    flex-direction: column;
    gap: var(--s-2);
  }
  .lrow {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--s-2) var(--s-4);
    font-size: var(--fs-control);
  }
  /* Four equal columns (TO has four buttons), so the descriptions of the rows line up. */
  .lbtns {
    display: grid;
    flex: none;
    grid-template-columns: repeat(4, 72px);
    gap: var(--s-2);
  }
  .lbtns button {
    height: var(--h-tile);
    padding: 0;
    font-family: var(--mono);
  }
</style>
