<script lang="ts">
  // The device rendering is landing/device.png from Open VibeKey (MIT), 328×968; hot spots and light rings are overlaid by percentage.
  import { t } from "../lib/i18n";
  import { CONTROL_NAMES } from "../model/labels";
  import type { LightEffect } from "../model/keymap";
  let {
    lights,
    selectedIndex,
    onPick,
  }: {
    lights: LightEffect[] | null;
    selectedIndex: number | null;
    /** Without it the picture is only a picture. */
    onPick?: (index: number) => void;
  } = $props();
  const ring = (i: number) => lights?.[i]?.mode ?? "off";
  const glow = (i: number) => String(0.3 + 0.7 * ((lights?.[i]?.brightness ?? 0) / 20));
  // [index, centre x%, centre y%, diameter as a percentage of the width]
  const SPOTS: [number, number, number, number][] = [
    [3, 49.7, 28.4, 70],
    [0, 49.7, 51.9, 37],
    [1, 49.7, 68.2, 37],
    [2, 49.7, 84.5, 37],
  ];
  const pct = (v: number) => `${v}%`;
</script>

<div class="device">
  <img src="/device.png" alt="" draggable="false" />
  {#each SPOTS as [i, x, y, d]}
    <svelte:element
      this={onPick ? "button" : "span"}
      class="bare spot"
      class:sel={selectedIndex === i}
      data-mode={ring(i)}
      style:--glow={glow(i)}
      style:left={pct(x - d / 2)}
      style:top={pct(y - ((d / 2) * 328) / 968)}
      style:width={pct(d)}
      style:height={pct((d * 328) / 968)}
      {...onPick && { onclick: () => onPick(i), "aria-label": t(CONTROL_NAMES[i]!) }}
    ></svelte:element>
  {/each}
</div>

<style>
  /* 295px high; the stage layout is based on this height. */
  .device {
    position: relative;
    width: 100px;
  }
  .device img {
    display: block;
    width: 100%;
    height: auto;
    user-select: none;
  }
  .spot {
    position: absolute;
    border-radius: 50%;
    border: 3px solid transparent;
  }
  button.spot:hover {
    border-color: var(--lamp-glow);
  }
  .spot[data-mode="solid"] {
    box-shadow:
      0 0 0 3px var(--lamp),
      0 0 14px 3px var(--lamp-glow);
    opacity: var(--glow, 1);
  }
  .spot[data-mode="breathe"] {
    box-shadow:
      0 0 0 3px var(--lamp),
      0 0 14px 3px var(--lamp-glow);
    animation: breathe 1.8s ease-in-out infinite;
  }
  .spot.sel {
    border: 2px solid var(--device-ink);
  }
  @keyframes breathe {
    0%,
    100% {
      opacity: 0.3;
    }
    50% {
      opacity: 1;
    }
  }
</style>
