<script lang="ts" generics="V extends string | number">
  /**
   * Drop-down list. Like Switch, it goes back to `value` when onChange is done,
   * so a write that failed is not shown as if it had worked. A null value shows
   * a dash.
   */
  let {
    options,
    value,
    role,
    label,
    disabled = false,
    onChange,
  }: {
    options: readonly { value: V; label: string }[];
    value: V | null | undefined;
    role: string;
    label: string;
    disabled?: boolean;
    onChange: (value: V) => Promise<unknown> | unknown;
  } = $props();
  const shown = $derived(value == null ? "" : String(value));
  async function change(e: Event & { currentTarget: HTMLSelectElement }) {
    const el = e.currentTarget;
    const picked = options.find((o) => String(o.value) === el.value);
    if (picked) await onChange(picked.value);
    el.value = shown;
  }
</script>

<select data-role={role} aria-label={label} value={shown} {disabled} onchange={change}>
  {#if value == null}<option value="">—</option>{/if}
  {#each options as o (o.value)}<option value={String(o.value)}>{o.label}</option>{/each}
</select>

<style>
  select {
    flex: none;
    white-space: nowrap;
  }
</style>
