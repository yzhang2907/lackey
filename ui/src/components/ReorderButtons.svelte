<script lang="ts">
  import { t } from "../lib/i18n";
  import Icon from "./Icon.svelte";

  /** Up / down / remove buttons of a list row. They are hidden until the enclosing `.reorder-row` is hovered, focused or selected (`.on`). */
  let {
    index,
    count,
    role,
    removeRole,
    removeLabel,
    removeDisabled = false,
    onMove,
    onRemove,
  }: {
    index: number;
    count: number;
    /** Prefix of the move buttons' data-role. */
    role: string;
    removeRole: string;
    removeLabel: string;
    removeDisabled?: boolean;
    onMove: (delta: -1 | 1) => void;
    onRemove: () => void;
  } = $props();
  // The row itself may select on click.
  const only = (run: () => void) => (e: MouseEvent) => {
    e.stopPropagation();
    run();
  };
</script>

<span class="ops">
  <button
    class="ghost small square"
    data-role={`${role}-up`}
    aria-label={t("Move up")}
    title={t("Move up")}
    disabled={index === 0}
    onclick={only(() => onMove(-1))}
  >
    <Icon name="up" size={14} />
  </button>
  <button
    class="ghost small square"
    data-role={`${role}-down`}
    aria-label={t("Move down")}
    title={t("Move down")}
    disabled={index === count - 1}
    onclick={only(() => onMove(1))}
  >
    <Icon name="down" size={14} />
  </button>
  <button
    class="ghost small square"
    data-role={removeRole}
    aria-label={removeLabel}
    title={removeLabel}
    disabled={removeDisabled}
    onclick={only(onRemove)}
  >
    <Icon name="close" size={14} />
  </button>
</span>

<style>
  .ops {
    display: flex;
    flex: none;
    gap: var(--s-half);
    opacity: 0;
    transition: opacity 120ms;
  }
  :global(.reorder-row:hover) .ops,
  :global(.reorder-row.on) .ops,
  :global(.reorder-row:focus-within) .ops {
    opacity: 1;
  }
</style>
