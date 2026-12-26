const FOCUSABLE = "button, input, select, a[href], [tabindex]";

/**
 * Svelte action for a dialog: moves the focus into it, keeps Tab inside, closes
 * on Escape, and gives the focus back when the dialog is gone.
 */
export function modal(node: HTMLElement, close: () => void) {
  const before = document.activeElement;
  const items = () =>
    [...node.querySelectorAll<HTMLElement>(FOCUSABLE)].filter(
      (e) => !e.matches(":disabled") && e.tabIndex >= 0,
    );
  const onKey = (e: KeyboardEvent) => {
    // While an input method is composing, Escape cancels the composition.
    if (e.isComposing) return;
    if (e.key === "Escape") {
      e.preventDefault();
      close();
    }
    if (e.key !== "Tab") return;
    const all = items();
    const at = all.indexOf(document.activeElement as HTMLElement);
    const leaving = at < 0 || at === (e.shiftKey ? 0 : all.length - 1);
    if (!leaving) return;
    e.preventDefault();
    all.at(e.shiftKey ? -1 : 0)?.focus();
  };
  window.addEventListener("keydown", onKey);
  items()[0]?.focus();
  return {
    destroy() {
      window.removeEventListener("keydown", onKey);
      if (before instanceof HTMLElement && before.isConnected) before.focus();
    },
  };
}
