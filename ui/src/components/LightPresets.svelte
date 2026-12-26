<script lang="ts">
  import { inStep } from "../lib/breathe";
  import { t } from "../lib/i18n";
  import type { LayerLighting } from "../model/keymap";
  import { LIGHT_PRESETS, looksLike } from "../model/presets";

  /** Tiles that set all lights of the layer at once, each with a small picture of the result. */
  let {
    lighting,
    onPick,
  }: { lighting: LayerLighting | null; onPick: (lighting: LayerLighting) => void } = $props();
  // [light, centre y, radius] in a 24x64 drawing of the device.
  const LAMPS: [number, number, number][] = [
    [3, 14, 8],
    [0, 32, 4],
    [1, 44, 4],
    [2, 56, 4],
  ];
</script>

<section>
  <h3>{t("Presets")}</h3>
  <div class="tiles" onanimationstart={inStep}>
    {#each LIGHT_PRESETS as p (p.name)}
      {@const on = !!lighting && looksLike(lighting, p.lighting)}
      <button
        class="bare tile"
        class:on
        aria-pressed={on}
        data-preset={p.name}
        onclick={() => onPick(p.lighting)}
      >
        <svg viewBox="0 0 24 64" width="24" height="64" aria-hidden="true">
          {#each LAMPS as [i, y, r]}
            {@const light = p.lighting.lights[i]!}
            {#if light.mode === "breathe"}
              <circle class="lamp" cx="12" cy={y} r={r * 0.6} />
              <circle class="wave" cx="12" cy={y} r={r + 0.5} />
            {:else}
              <circle class="socket" cx="12" cy={y} {r} />
            {/if}
            {#if light.mode === "solid"}
              <circle
                class="lamp"
                cx="12"
                cy={y}
                {r}
                opacity={0.3 + (0.7 * light.brightness) / 20}
              />
            {/if}
          {/each}
        </svg>
        {t(p.name)}
      </button>
    {/each}
  </div>
</section>

<style>
  section {
    display: grid;
    gap: var(--s-3);
  }
  .tiles {
    display: grid;
    grid-template-columns: repeat(6, 1fr);
    gap: var(--s-3);
  }
  .tile {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--s-2);
    padding: var(--s-3);
    background: var(--card);
    border-radius: var(--r-lg);
    font-size: var(--fs-control);
  }
  .tile:hover {
    background: var(--control);
  }
  .tile.on {
    box-shadow: var(--ring);
  }
  .socket {
    fill: var(--switch-off);
    opacity: 0.4;
  }
  .lamp {
    fill: var(--lamp);
  }
  /* A ring around a small lamp, so that breathing differs from a dim light in a still picture too. */
  .wave {
    fill: none;
    stroke: var(--lamp);
    animation: var(--breathe);
  }
</style>
