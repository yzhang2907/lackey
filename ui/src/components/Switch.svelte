<script lang="ts">
  /**
   * On / off switch. A click flips the DOM state at once; when onChange is done
   * the switch goes back to `checked`, so a write that failed, or that read
   * back another value, is not shown as if it had worked.
   */
  let {
    checked,
    label,
    role,
    disabled = false,
    onChange,
  }: {
    checked: boolean;
    label: string;
    role: string;
    disabled?: boolean;
    onChange: (want: boolean) => Promise<unknown> | unknown;
  } = $props();
  async function change(e: Event & { currentTarget: HTMLInputElement }) {
    const el = e.currentTarget;
    await onChange(el.checked);
    el.checked = checked;
  }
</script>

<input type="checkbox" data-role={role} aria-label={label} {checked} {disabled} onchange={change} />

<style>
  input {
    appearance: none;
    position: relative;
    flex: none;
    width: 36px;
    height: 20px; /* stylelint-disable-line declaration-property-value-disallowed-list -- fits a 16px thumb */
    padding: 0;
    border-radius: var(--r-full);
    background: var(--switch-off);
    box-shadow: none;
    cursor: pointer;
    transition: background 120ms;
  }
  input::after {
    content: "";
    position: absolute;
    top: 2px;
    left: 2px;
    width: 16px;
    height: 16px; /* stylelint-disable-line declaration-property-value-disallowed-list -- the thumb */
    border-radius: 50%;
    background: var(--thumb);
    transition: left 120ms;
  }
  input:checked {
    background: var(--accent);
  }
  input:checked::after {
    left: 18px;
    background: var(--on-accent);
  }
  input:disabled {
    opacity: 0.45;
    cursor: default;
  }
</style>
