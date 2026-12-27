<script lang="ts">
  import { wedgeCenter } from "../lib/wedge";
  // The name of option i of n on a round dial. A long name wraps inside its wedge, and is cut off
  // after the third line.
  let {
    text,
    n,
    i,
    c,
    outer,
    knob,
    selected,
  }: {
    text: string | number;
    n: number;
    i: number;
    c: number;
    outer: number;
    knob: number;
    selected: boolean;
  } = $props();
  // With many options the wedges are narrow, so their names sit further out, where they are wider.
  const r = $derived(knob + (outer - knob) * (n > 6 ? 0.58 : 0.5));
  const p = $derived(wedgeCenter(n, i, r, c, c));
  const chord = $derived(n > 2 ? 2 * r * Math.sin(Math.PI / n) : Infinity);
  const width = $derived(Math.min(outer - knob - 16, chord - 8));
</script>

<div
  class="label"
  class:sel={selected}
  style:left={`${p.x}px`}
  style:top={`${p.y}px`}
  style:width={`${width}px`}
>
  <span>{text}</span>
</div>

<style>
  .label {
    position: absolute;
    transform: translate(-50%, -50%);
    line-height: 1.15;
    font-weight: 500;
    text-align: center;
    pointer-events: none;
    transition: color var(--dial-turn, 0s);
  }
  .sel {
    color: var(--dial-choice);
    font-weight: 700;
  }
  .label span {
    display: -webkit-box;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 3;
    line-clamp: 3;
    overflow: hidden;
    overflow-wrap: anywhere;
    hyphens: auto;
  }
</style>
