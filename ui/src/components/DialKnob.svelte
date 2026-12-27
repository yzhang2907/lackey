<script lang="ts">
  // The knob of the device as an SVG part, seen from above, with a mark that points at `angle`
  // degrees clockwise from 12 o'clock.
  let { c, r, angle }: { c: number; r: number; angle: number } = $props();
  const id = $props.id();
</script>

<defs>
  <linearGradient id={`${id}-face`} x1="0" y1="0" x2="1" y2="1">
    <stop offset="0" stop-color="#fafafa" />
    <stop offset="1" stop-color="#cfd2d4" />
  </linearGradient>
</defs>
<g class="knob">
  <circle cx={c} cy={c} {r} fill={`url(#${id}-face)`} />
  <line
    class="dial"
    style:transform={`rotate(${angle}deg)`}
    x1={c}
    x2={c}
    y1={c - r * 0.84}
    y2={c - r * 0.6}
    stroke="#e0a400"
    stroke-width={r / 10}
    stroke-linecap="round"
  />
</g>

<style>
  .knob {
    pointer-events: none;
  }
  .dial {
    transform-origin: center;
    transition: transform var(--dial-turn, 0s) ease-out;
  }
</style>
