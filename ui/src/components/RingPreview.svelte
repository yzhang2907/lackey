<script lang="ts">
  import { t } from "../lib/i18n";
  import { wedgePath } from "../lib/wedge";
  import type { Slot } from "../model/halo";
  import DialKnob from "./DialKnob.svelte";
  import DialLabel from "./DialLabel.svelte";
  let {
    slots,
    selected,
    onPick,
  }: { slots: Slot[]; selected: number; onPick: (i: number) => void } = $props();
  // The preview only shows which slot is selected; action names are in the list on the right. Its size is reduced to 260 to leave height for the keycode palette below.
  const SIZE = 260,
    C = 130,
    OUTER = 124,
    KNOB = 43,
    GAP = 4,
    ROUND = 5;
</script>

<div class="ring" data-control="3" style:width={`${SIZE}px`}>
  <svg width={SIZE} height={SIZE} viewBox={`0 0 ${SIZE} ${SIZE}`}>
    <circle class="disc" cx={C} cy={C} r={OUTER} />
    {#each slots as _s, i}
      <path
        class="wedge"
        class:sel={i === selected}
        data-index={i}
        stroke-width={2 * ROUND}
        d={wedgePath(slots.length, i, OUTER, KNOB, C, C, GAP + ROUND)}
        role="button"
        tabindex="0"
        onmousedown={(e) => e.preventDefault()}
        onclick={() => onPick(i)}
        onkeydown={(e) => e.key === "Enter" && onPick(i)}
      />
    {/each}
    <DialKnob c={C} r={KNOB} angle={(selected * 360) / slots.length} />
  </svg>
  {#each slots as s, i}
    <div class="name" class:empty={!s.action}>
      <DialLabel
        text={s.action ? s.label || t("(unnamed)") : i + 1}
        n={slots.length}
        {i}
        c={C}
        outer={OUTER}
        knob={KNOB}
        selected={i === selected}
      />
    </div>
  {/each}
</div>

<style>
  .ring {
    position: relative;
    --dial-choice: var(--on-accent);
  }
  .ring svg {
    display: block;
  }
  .disc {
    fill: var(--track);
  }
  .wedge {
    fill: var(--track);
    stroke: var(--track);
    stroke-linejoin: round;
    cursor: pointer;
  }
  .wedge:hover {
    fill: var(--control);
    stroke: var(--control);
  }
  .wedge.sel {
    fill: var(--own);
    stroke: var(--own);
  }
  /* Mouse clicks do not take focus (see onmousedown); keyboard focus is shown with the edge instead of a bounding-box outline. */
  .wedge:focus {
    outline: none;
  }
  .wedge:focus-visible {
    stroke: var(--text);
  }
  .name {
    font-size: var(--fs-note);
    color: var(--text);
  }
  .name.empty {
    color: var(--muted);
  }
</style>
