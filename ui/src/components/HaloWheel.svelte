<script lang="ts">
  import { t } from "../lib/i18n";
  import { wedgePath, wedgeCenter } from "../lib/wedge";
  import type { Halo } from "../model/keymap";
  let { halo, selected, size }: { halo: Halo | null; selected: number; size: number } = $props();
  const outer = $derived(size / 2 - 4);
  const inner = $derived(outer * 0.6);
  const c = $derived(size / 2);
  const n = $derived(halo?.options.length ?? 0);
  const labelR = $derived((outer + inner) / 2);
  const fontSize = $derived(n > 6 ? 12 : 13);
</script>

{#if halo}
  <div class="wheel" style:width={`${size}px`}>
    <svg width={size} height={size} viewBox={`0 0 ${size} ${size}`}>
      {#each halo.options as _o, i}
        <path
          class="wedge"
          class:sel={i === selected}
          data-index={i}
          d={wedgePath(n, i, outer, inner, c, c)}
        />
      {/each}
      {#each halo.options as o, i}
        {@const p = wedgeCenter(n, i, labelR, c, c)}
        <text
          class="label"
          class:sel={i === selected}
          x={p.x}
          y={p.y}
          font-size={fontSize}
          text-anchor="middle"
          dominant-baseline="middle"
        >
          {o.label}
        </text>
      {/each}
    </svg>
    <div
      class="center"
      style:top={`${c}px`}
      style:width={`${inner * 1.45}px`}
      style:height={`${inner * 1.45}px`}
    >
      {halo.options[selected]?.label ?? halo.name}
    </div>
    <div class="hint"><span>{t("Turn to choose, press to confirm, any key cancels")}</span></div>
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
  }
  .wheel:lang(ja) {
    font-family:
      -apple-system, "Segoe UI", "Hiragino Sans", "Noto Sans CJK JP", "Yu Gothic UI", system-ui,
      sans-serif;
  }
  .wedge {
    fill: rgba(28, 35, 43, 0.92);
    stroke: rgba(238, 242, 245, 0.16);
    stroke-width: 1.5;
    transition: fill 90ms;
  }
  .wedge.sel {
    fill: #ffc940;
  }
  .label {
    fill: #eef2f5;
    pointer-events: none;
  }
  .label.sel {
    fill: #1c232b;
    font-weight: 700;
  }
  .center {
    position: absolute;
    left: 50%;
    transform: translate(-50%, -50%);
    border-radius: 50%;
    background: rgba(22, 28, 34, 0.96);
    border: 2px solid rgba(255, 201, 64, 0.6);
    display: flex;
    align-items: center;
    justify-content: center;
    text-align: center;
    font-weight: 600;
    padding: 8px;
    box-sizing: border-box;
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
    font-size: 12px;
    line-height: 20px;
    padding: 0 12px;
    border-radius: 999px;
  }
</style>
