<script lang="ts">
  import { t, type Key } from "../lib/i18n";
  import KeyGrid from "./KeyGrid.svelte";
  import OutputModeSegment from "./OutputModeSegment.svelte";
  import ComboRecorder from "./ComboRecorder.svelte";
  import type { IconName } from "../lib/icons";
  import Icon from "./Icon.svelte";
  import ItemCard from "./ItemCard.svelte";
  import { CATEGORIES, type CategoryId } from "../model/codes";
  import { actionLabel, CONTROL_NAMES } from "../model/labels";
  import {
    appIdOf,
    effectiveAction,
    isRotation,
    layerAction,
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
    isInherited,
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
  const sel = $derived(draft.selection);
  const control = $derived(draft.map ? resolvedControl(draft.map, sel.layer, sel.index) : null);
  const gestureName: Record<string, Key> = { press: "Press", double: "Double", long: "Long press" };
  const action = $derived(control && effectiveAction(control, sel.gesture));
  const current = $derived(action && "keyboard" in action ? action.keyboard._0 : null);
  // How a key is sent matters only where the selected layer has a key or mouse button of its own.
  const hasBehavior = $derived(
    !actionMode &&
      !!draft.map &&
      !isInherited(draft.map, sel) &&
      !!current?.some((e) => e.type !== 2 || e.code !== 0),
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
  // One row per kind of layer switch, with a button for each layer.
  const LAYER_ROWS: { kind: LayerActionKind; name: Key; targets: number[]; hint?: Key }[] = [
    { kind: "momentaryLayer", name: "While held, use layer", targets: [1, 2, 3] },
    { kind: "toggleLayer", name: "Turn layer on or off", targets: [1, 2, 3] },
    {
      kind: "toLayer",
      name: "Switch to layer",
      targets: [0, 1, 2, 3],
      hint: "Turns the other layers off",
    },
    {
      kind: "oneShotLayer",
      name: "For the next press, use layer",
      targets: [1, 2, 3],
      hint: "Or the next knob turn",
    },
  ];
  // Rust rejects a layer that is active while held on a double press.
  const blocked = (kind: LayerActionKind) => kind === "momentaryLayer" && sel.gesture === "double";
  const ARROWS: [IconName, string, number, number][] = [
    ["up", "↑", 0, -1],
    ["down", "↓", 0, 1],
    ["left", "←", -1, 0],
    ["right", "→", 1, 0],
  ];
  const MAX_POINTER_STEP = 1000;
  // Input outside the range is clamped, so no value that Rust would reject is written.
  const clamp = (n: number, max: number) => Math.min(max, Math.max(1, Math.round(n) || 1));
  let notches = $state(3);
  const scroll = (dx: number, dy: number) => {
    const n = clamp(notches, MAX_SCROLL_NOTCHES);
    emitAction({ scroll: { _0: { dx: dx * n, dy: dy * n } } });
  };
  let step = $state(20);
  const movePointer = (dx: number, dy: number) => {
    const n = clamp(step, MAX_POINTER_STEP);
    emitAction({ pointerMove: { _0: { dx: dx * n, dy: dy * n } } });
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

{#snippet arrows(role: string, name: string, onMove: (dx: number, dy: number) => void)}
  <span>{name}</span>
  <span class="tiles" data-role={role}>
    {#each ARROWS as [icon, symbol, dx, dy]}
      <button aria-label={`${name} ${symbol}`} onclick={() => onMove(dx, dy)}>
        <Icon name={icon} />
      </button>
    {/each}
  </span>
{/snippet}

<section class="panel" data-control={actionMode ? undefined : sel.index}>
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
              {t("Same as layer 0")}
            </button>{/if}<button
            class="ghost small muted"
            onclick={() => (draft = clearGesture(draft))}
          >
            {t("Clear")}
          </button>{/if}
        {#if hasBehavior}<div class="mode">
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
          <div class="moves">
            {@render arrows("scroll", t("Scroll"), scroll)}
            <label>
              <input
                type="number"
                data-role="scroll-notches"
                min="1"
                max={MAX_SCROLL_NOTCHES}
                bind:value={notches}
              />
              {t("notches each time")}
            </label>
            {@render arrows("pointer", t("Move pointer"), movePointer)}
            <label>
              <input
                type="number"
                data-role="pointer-step"
                min="1"
                max={MAX_POINTER_STEP}
                bind:value={step}
              />
              {t("px each time")}
            </label>
          </div>
        {/if}
      {:else if category === "layer"}
        <div class="layers">
          {#each LAYER_ROWS as row}
            <span>{t(row.name)}</span>
            <span class="tiles" data-role={row.kind}>
              {#each row.targets as l}
                {@const act = layerAction(row.kind, l)}
                <button
                  disabled={blocked(row.kind)}
                  title={blocked(row.kind) ? t("A double press cannot be held") : undefined}
                  aria-label={actionLabel(act)}
                  onclick={() => (draft = assignAction(draft, act))}
                >
                  {l}
                </button>
              {/each}
            </span>
            <span class="muted">{row.hint ? t(row.hint) : ""}</span>
          {/each}
        </div>
      {:else if category === "halo"}
        <p class="muted">
          {t("A ring menu on the screen. Turn the knob to choose, press it to confirm.")}
        </p>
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
    flex: 1;
    min-height: 0;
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
    color: var(--own, var(--accent));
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
  .cards .new {
    width: var(--w-item);
    height: var(--h-tile);
    border: 1px dashed var(--muted);
    color: var(--muted);
  }
  /* Rows of a name, square buttons, and what goes with them. */
  .moves,
  .layers {
    display: grid;
    grid-template-columns: repeat(3, auto);
    align-items: center;
    justify-content: start;
    gap: var(--s-2) var(--s-4);
    font-size: var(--fs-control);
  }
  .moves {
    margin-top: var(--s-4);
  }
  .tiles,
  .moves label {
    display: flex;
    align-items: center;
    gap: var(--s-2);
  }
  .tiles button {
    width: var(--h-tile);
    height: var(--h-tile);
    padding: 0;
  }
  .moves input {
    width: 72px;
  }
</style>
