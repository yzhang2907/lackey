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
    width: 36px;
    height: 20px;
    border-radius: 999px;
    background: var(--card-on);
    border: 0;
    padding: 0;
    position: relative;
    cursor: pointer;
    margin: 0;
  }
  input::after {
    content: "";
    position: absolute;
    top: 2px;
    left: 2px;
    width: 16px;
    height: 16px;
    border-radius: 50%;
    background: var(--text);
    transition: left 120ms;
  }
  input:checked {
    background: var(--accent);
  }
  input:checked::after {
    left: 18px;
    background: var(--accent-text);
  }
</style>
