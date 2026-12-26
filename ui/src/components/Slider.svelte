<script lang="ts">
  /**
   * Slider with its number. The number follows the thumb during a drag. Like
   * Switch, it goes back to `value` when onChange is done, so a write that
   * failed is not shown as if it had worked. A null value shows a dash.
   */
  let {
    value,
    max,
    label,
    role,
    disabled = false,
    onInput,
    onChange,
  }: {
    value: number | null | undefined;
    max: number;
    label: string;
    role?: string;
    disabled?: boolean;
    /** Called on every step of a drag. */
    onInput?: (value: number) => void;
    /** Called once, when the thumb is released. */
    onChange?: (value: number) => Promise<unknown> | unknown;
  } = $props();
  let dragged = $state<number | null>(null);
  const shown = $derived(dragged ?? value ?? 0);
  function input(e: Event & { currentTarget: HTMLInputElement }) {
    dragged = Number(e.currentTarget.value);
    onInput?.(dragged);
  }
  async function change(e: Event & { currentTarget: HTMLInputElement }) {
    const el = e.currentTarget;
    await onChange?.(Number(el.value));
    dragged = null;
    el.value = String(value ?? 0);
  }
</script>

<span class="slider" class:disabled>
  <input
    type="range"
    min="0"
    {max}
    data-role={role}
    aria-label={label}
    value={shown}
    style:--part={shown / max}
    {disabled}
    oninput={input}
    onchange={change}
  />
  <output>{value == null ? "—" : shown}</output>
</span>

<style>
  .slider {
    display: inline-flex;
    align-items: center;
    gap: var(--s-2);
  }
  .disabled {
    opacity: 0.45;
  }
  output {
    width: 2.5ch;
    font-size: var(--fs-control);
    font-variant-numeric: tabular-nums;
    text-align: right;
  }
  input {
    appearance: none;
    flex: 1;
    width: 160px;
    padding: 0;
    background: none;
    box-shadow: none;
    cursor: pointer;
  }
  input:disabled {
    cursor: default;
  }
  /* The filled part ends under the middle of the 16px thumb. */
  input::-webkit-slider-runnable-track {
    --end: calc(8px + var(--part) * (100% - 16px));
    height: var(--s-1);
    border-radius: var(--r-full);
    background: linear-gradient(to right, var(--accent) var(--end), var(--switch-off) var(--end));
  }
  input::-webkit-slider-thumb {
    appearance: none;
    width: 16px;
    height: 16px; /* stylelint-disable-line declaration-property-value-disallowed-list -- the thumb */
    margin-top: -6px; /* stylelint-disable-line declaration-property-value-disallowed-list -- centres it on the track */
    border-radius: 50%;
    background: var(--thumb);
    box-shadow:
      0 0 0 1px var(--control-line),
      0 1px 0 1px var(--control-lip);
  }
</style>
