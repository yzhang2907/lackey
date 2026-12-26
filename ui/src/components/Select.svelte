<script lang="ts" generics="V extends string | number">
  import Icon from "./Icon.svelte";

  /**
   * Drop-down list. Like Switch, it goes back to `value` when onChange is done,
   * so a write that failed is not shown as if it had worked. A null value shows
   * the placeholder.
   */
  let {
    options,
    value,
    role,
    label,
    placeholder = "—",
    disabled = false,
    onChange,
    onClear,
  }: {
    options: readonly { value: V; label: string }[];
    value: V | null | undefined;
    role: string;
    label: string;
    placeholder?: string;
    disabled?: boolean;
    onChange: (value: V) => Promise<unknown> | unknown;
    /** Keeps the placeholder in the list, to go back to no value. */
    onClear?: () => void;
  } = $props();
  const shown = $derived(value == null ? "" : String(value));
  async function change(e: Event & { currentTarget: HTMLSelectElement }) {
    const el = e.currentTarget;
    const picked = options.find((o) => String(o.value) === el.value);
    if (picked) await onChange(picked.value);
    else if (el.value === "") onClear?.();
    el.value = shown;
  }
</script>

<span class="select" class:disabled>
  <select data-role={role} aria-label={label} value={shown} {disabled} onchange={change}>
    {#if value == null || onClear}<option value="">{placeholder}</option>{/if}
    {#each options as o (o.value)}<option value={String(o.value)}>{o.label}</option>{/each}
  </select>
  <Icon name="chevron" size={14} />
</span>

<style>
  .select {
    position: relative;
    display: inline-flex;
    flex: none;
    width: var(--w-select);
  }
  .disabled {
    opacity: 0.45;
  }
  select {
    appearance: none;
    width: 100%;
    padding: 0 var(--s-6) 0 var(--s-3);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    background: var(--control);
    box-shadow: var(--cap);
    cursor: pointer;
  }
  select:enabled:hover {
    background: var(--control-hover);
  }
  select:disabled {
    opacity: 1;
    cursor: default;
  }
  option {
    background: var(--popover);
    color: var(--text);
  }
  /* The same distance from the right edge as the text from the left one. */
  .select :global(.icon) {
    position: absolute;
    top: 0;
    bottom: 0;
    right: var(--s-3);
    margin: auto 0;
    color: var(--muted);
    pointer-events: none;
  }
</style>
