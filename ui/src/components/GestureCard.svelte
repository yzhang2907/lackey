<script lang="ts">
  import { t, type Key } from "../lib/i18n";
  import { actionLabel } from "../model/labels";
  import {
    effectivePress,
    effectiveDouble,
    effectiveLong,
    GESTURES,
    type ControlActionMap,
    type Gesture,
    type Halo,
    type NamedHostAction,
  } from "../model/keymap";
  let {
    index,
    control,
    selected,
    halos,
    library = [],
    onPick,
    layer,
    override,
  }: {
    index: number;
    control: ControlActionMap;
    selected: Gesture | null;
    halos: Halo[];
    library?: NamedHostAction[];
    onPick: (g: Gesture) => void;
    layer: number;
    override?: ControlActionMap;
  } = $props();
  const GKEY = { press: "press", double: "doublePress", long: "longPress" } as const;
  const inherited = (g: Gesture) =>
    layer !== 0 && (!override || (override.inheritedGestures ?? []).includes(GKEY[g]));
  const text = (g: Gesture) => {
    if (inherited(g)) return t("Transparent");
    const a =
      g === "press"
        ? effectivePress(control)
        : g === "double"
          ? effectiveDouble(control)
          : effectiveLong(control);
    if (g !== "press" && !a) return t("None");
    return actionLabel(a, null, halos, library);
  };
  const unset = (g: Gesture) =>
    inherited(g) ||
    (g === "double" && !effectiveDouble(control)) ||
    (g === "long" && !effectiveLong(control));
  const names: Record<Gesture, Key> = { press: "Press", double: "Double", long: "Long press" };
  const gestures = $derived(index >= 4 ? (["press"] as Gesture[]) : [...GESTURES]);
</script>

<div class="card">
  {#each gestures as g}
    <button class="bare g" class:on={selected === g} onclick={() => onPick(g)}>
      <small>{t(names[g])}</small>
      <span class:mark={unset(g)} title={text(g)}>{text(g)}</span>
    </button>
  {/each}
</div>

<style>
  .card {
    display: flex;
    gap: var(--s-1);
    min-width: 0;
    padding: var(--s-1);
    background: var(--card);
    border-radius: var(--r-lg);
  }
  .g {
    display: flex;
    flex: 1;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: var(--s-1);
    min-width: 0;
    padding: 0 var(--s-2);
    line-height: 1.4;
  }
  .g:hover {
    background: var(--hover);
  }
  .g.on {
    box-shadow: var(--ring);
  }
  .g small,
  .g span {
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .g small {
    color: var(--muted);
    font-size: var(--fs-note);
  }
  .g span {
    font-size: var(--fs-control);
  }
  .g .mark {
    color: var(--muted);
  }
</style>
