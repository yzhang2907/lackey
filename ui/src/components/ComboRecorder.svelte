<script lang="ts">
  import { t } from "../lib/i18n";
  import { usageFromCode, isModifier, comboEntries, MODIFIER_USAGES } from "../model/hidcodes";
  import { CATEGORIES } from "../model/codes";
  import { keyName, entriesLabel } from "../model/labels";
  import type { KeyEntry } from "../model/keymap";
  import Select from "./Select.svelte";

  /** Recorder box: focus it and press real keys; modifiers accumulate, the main key is replaced. Modifiers can also be ticked and the main key chosen by hand. */
  let { onAssign, assignLabel }: { onAssign: (entries: KeyEntry[]) => void; assignLabel?: string } =
    $props();
  let mods = $state<Set<number>>(new Set());
  let main = $state<number | null>(null);
  let hint = $state("");
  const entries = $derived(comboEntries(mods, main));
  const MAIN_KEYS = CATEGORIES.filter((c) =>
    ["common", "letters", "fkeys", "keypad"].includes(c.id),
  )
    .flatMap((c) => c.keycaps ?? [])
    .filter((k) => !isModifier(k.entry.code) && k.entry.code > 1)
    .map((k) => ({ value: k.entry.code, label: keyName(k.entry) }));

  function onKey(e: KeyboardEvent) {
    e.preventDefault();
    if (e.code === "Escape") {
      mods = new Set();
      main = null;
      hint = "";
      return;
    }
    const usage = usageFromCode(e.code);
    if (usage === null) {
      hint = t("That key is not supported");
      return;
    }
    hint = "";
    if (isModifier(usage)) {
      const s = new Set(mods);
      s.add(usage);
      mods = s;
    } else main = usage;
  }
  function toggleMod(u: number) {
    const s = new Set(mods);
    if (s.has(u)) s.delete(u);
    else s.add(u);
    mods = s;
  }
  function assign() {
    if (!entries.length) return;
    onAssign(entries);
    mods = new Set();
    main = null;
    hint = "";
  }
</script>

<div class="combo">
  <!-- WebKit on macOS does not focus a button that is clicked, and only a focused one gets the keys. -->
  <button
    class="bare rec"
    data-role="combo-rec"
    onclick={(e) => e.currentTarget.focus()}
    onkeydown={onKey}
  >
    <span class="preview">
      {entries.length ? entriesLabel(entries) : t("Click here, then press the combo")}
    </span>
    <small class:bad={!!hint}>{hint || (entries.length ? t("Press Esc to clear") : "")}</small>
  </button>
  <div class="manual">
    {#each MODIFIER_USAGES as u}
      <label class="chip" class:on={mods.has(u)}>
        <input
          type="checkbox"
          data-mod={u}
          checked={mods.has(u)}
          onchange={() => toggleMod(u)}
        />{keyName({ type: 2, code: u })}
      </label>
    {/each}
    <Select
      role="combo-main"
      label={t("Main key…")}
      placeholder={t("Main key…")}
      options={MAIN_KEYS}
      value={main}
      onChange={(code) => {
        main = code;
      }}
      onClear={() => {
        main = null;
      }}
    />
    <button data-role="combo-assign" disabled={!entries.length} onclick={assign}>
      {assignLabel ?? t("Assign combo")}
    </button>
  </div>
</div>

<style>
  .combo {
    display: flex;
    flex-direction: column;
    gap: var(--s-3);
  }
  /* A field to type into, so it looks like one. */
  .rec {
    position: relative;
    padding: var(--s-5);
    border-radius: var(--r-lg);
    background: var(--field);
    box-shadow: inset 0 0 0 1px var(--control-line);
  }
  .rec:focus {
    outline: none;
    box-shadow: var(--ring);
  }
  .preview {
    font-size: var(--fs-title);
    font-weight: 600;
  }
  /* Below the centred text, which stays in place when a hint appears. */
  .rec small {
    position: absolute;
    left: 0;
    right: 0;
    bottom: var(--s-1);
    color: var(--muted);
    font-size: var(--fs-note);
  }
  .rec small.bad {
    color: var(--bad);
  }
  .manual {
    position: relative;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--s-2);
  }
  .chip {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    min-width: var(--h-control);
    height: var(--h-control);
    padding: 0 var(--s-3);
    border-radius: var(--r-md);
    background: var(--control);
    box-shadow: var(--cap);
    font-size: var(--fs-control);
    cursor: pointer;
    user-select: none;
  }
  .chip:hover {
    background: var(--control-hover);
  }
  .chip.on {
    box-shadow: var(--ring);
  }
  .chip input {
    position: absolute;
    width: 0;
    opacity: 0;
  }
  .chip:focus-within {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }
</style>
