<script lang="ts">
  import type { IconName } from "../lib/icons";
  import Icon from "./Icon.svelte";
  import { keyName } from "../model/labels";
  import type { Keycap } from "../model/codes";
  import type { KeyEntry } from "../model/keymap";
  let {
    keycaps,
    current,
    onPick,
  }: { keycaps: Keycap[]; current: KeyEntry[] | null; onPick: (entries: KeyEntry[]) => void } =
    $props();
  /** Keys that show an icon, by the label they have in running text. */
  const KEY_ICONS: Record<string, IconName> = {
    "⌫": "backspace",
    "↑": "up",
    "↓": "down",
    "←": "left",
    "→": "right",
  };
  const isOn = (k: Keycap) =>
    !!current &&
    current.length === 1 &&
    current[0]!.type === k.entry.type &&
    current[0]!.code === k.entry.code;
</script>

<div class="grid">
  {#each keycaps as k}
    {@const label = keyName(k.entry)}
    {@const icon = KEY_ICONS[label]}
    <button
      class:on={isOn(k)}
      class:long={label.length > 8}
      aria-label={icon && label}
      onclick={() => onPick([k.entry])}
    >
      {#if icon}<Icon name={icon} />{:else}{label}{/if}
    </button>
  {/each}
</div>

<style>
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(80px, 1fr));
    gap: var(--s-2);
  }
  .grid button {
    height: var(--h-tile);
    padding: 0 var(--s-1);
    line-height: 1.2;
    white-space: normal;
  }
  .grid button.on {
    box-shadow: var(--ring);
  }
  .grid button.long {
    font-size: var(--fs-note);
  }
</style>
