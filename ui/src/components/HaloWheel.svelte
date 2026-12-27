<script lang="ts">
  import { untrack } from "svelte";
  import { t } from "../lib/i18n";
  import { nearestTurn, wedgePath } from "../lib/wedge";
  import type { Halo } from "../model/keymap";
  import DialKnob from "./DialKnob.svelte";
  import DialLabel from "./DialLabel.svelte";
  let { halo, selected, size }: { halo: Halo | null; selected: number; size: number } = $props();
  const c = $derived(size / 2);
  const outer = $derived(c - 4);
  const knob = $derived(outer * 0.35);
  const n = $derived(halo?.options.length ?? 0);
  // The highlight keeps this distance to the rim, the knob and its neighbours.
  const GAP = 6;
  const ROUND = 7;
  const fontSize = $derived(Math.max(11, Math.round(size / 26)));
  // The hint has one line below the dial.
  const hintSize = $derived(Math.min(12, size / 28));
  // Steps turned so far; it may leave 0..n so that going from the last option to the first is one step.
  let turn = $state(0);
  $effect.pre(() => {
    turn = nearestTurn(
      untrack(() => turn),
      selected,
      n,
    );
  });
  const angle = $derived((turn * 360) / Math.max(n, 1));
</script>

{#if halo}
  <div class="wheel" style:width={`${size}px`}>
    <!-- A halo that opens another one starts at its own selection instead of turning there. -->
    {#key halo}
      <svg width={size} height={size} viewBox={`0 0 ${size} ${size}`}>
        <circle class="disc" cx={c} cy={c} r={outer} />
        <g class="dial" style:transform={`rotate(${angle}deg)`}>
          <path
            class="sel"
            data-index={selected}
            stroke-width={2 * ROUND}
            d={wedgePath(n, 0, outer, knob, c, c, GAP + ROUND)}
          />
        </g>
        <DialKnob {c} r={knob} {angle} />
      </svg>
      <div style:font-size={`${fontSize}px`}>
        {#each halo.options as o, i}
          <DialLabel text={o.label} {n} {i} {c} {outer} {knob} selected={i === selected} />
        {/each}
      </div>
    {/key}
    <div class="hint" style:font-size={`${hintSize}px`}>
      <span>{t("Turn to choose, press to confirm, any key cancels")}</span>
    </div>
  </div>
{/if}

<style>
  :global(html, body) {
    margin: 0;
    background: transparent;
    overflow: hidden;
  }
  /* The overlay is drawn over any wallpaper, so it does not follow the theme, but uses the colours of the main UI's dark theme. The choice has the colour of the knob. */
  .wheel {
    position: relative;
    font:
      13px/1.3 -apple-system,
      "Segoe UI",
      "Noto Sans CJK SC",
      "PingFang SC",
      system-ui,
      sans-serif;
    color: #eef2f5;
    --dial-turn: 110ms;
    --dial-choice: #1c232b;
  }
  .wheel:lang(ja) {
    font-family:
      -apple-system, "Segoe UI", "Hiragino Sans", "Noto Sans CJK JP", "Yu Gothic UI", system-ui,
      sans-serif;
  }
  .wheel svg {
    display: block;
  }
  .disc {
    fill: rgba(28, 35, 43, 0.96);
    stroke: rgba(238, 242, 245, 0.16);
  }
  .dial {
    transform-origin: center;
    transition: transform var(--dial-turn) ease-out;
  }
  path.sel {
    fill: #ffc940;
    stroke: #ffc940;
    stroke-linejoin: round;
  }
  .hint {
    text-align: center;
    height: 28px;
    margin-top: 2px;
  }
  .hint span {
    display: inline-block;
    color: rgba(238, 242, 245, 0.75);
    background: rgba(28, 35, 43, 0.85);
    line-height: 20px;
    padding: 0 10px;
    white-space: nowrap;
    border-radius: 999px;
  }
  @media (prefers-reduced-motion: reduce) {
    .wheel {
      --dial-turn: 0s;
    }
  }
</style>
