<script lang="ts">
  // The device rendering is landing/device.png from Open VibeKey (MIT), 328×968; hot spots and lights are overlaid by percentage.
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
  const mode = (i: number) => lights?.[i]?.mode ?? "off";
  const glow = (i: number) => String(0.3 + 0.7 * ((lights?.[i]?.brightness ?? 0) / 20));
  // [index, centre x%, centre y%, size as a percentage of the width]; the knob is round, the keys are square.
  const SPOTS: [number, number, number, number][] = [
    [3, 49.7, 28.4, 70],
    [0, 49.8, 51.3, 46.3],
    [1, 49.8, 67.7, 46.3],
    [2, 49.8, 84.1, 46.3],
  ];
  const pct = (v: number) => `${v}%`;
</script>

<div class="device">
  <img src="/device.png" alt="" draggable="false" />
  {#each SPOTS as [i, x, y, d]}
    <svelte:element
      this={onPick ? "button" : "span"}
      class="bare spot"
      class:round={i === 3}
      class:sel={selectedIndex === i}
      data-mode={mode(i)}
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
    border: 2px solid transparent;
    border-radius: 2px; /* stylelint-disable-line declaration-property-value-disallowed-list -- the corners of the keys in the picture */
  }
  .spot.round {
    border-radius: 50%;
  }
  button.spot:hover {
    border-color: var(--lamp-glow);
  }
  .spot.sel,
  button.spot.sel:hover {
    border-color: var(--device-accent);
  }
  /* The light is a soft glow, and has its own element so that its opacity leaves the outline alone. */
  .spot::before {
    position: absolute;
    inset: 0;
    border-radius: inherit;
    content: "";
  }
  .spot[data-mode="solid"]::before,
  .spot[data-mode="breathe"]::before {
    box-shadow:
      inset 0 0 8px 2px var(--lamp),
      0 0 10px 2px var(--lamp-glow);
    opacity: var(--glow, 1);
  }
  .spot[data-mode="breathe"]::before {
    animation: breathe 1.8s ease-in-out infinite;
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
