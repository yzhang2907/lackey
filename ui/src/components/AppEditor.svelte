<script lang="ts">
  import { t, colon } from "../lib/i18n";
  import { modal } from "../lib/modal";
  import { platform } from "../lib/platform";
  import { openWindows, windowName } from "../lib/windows.svelte";
  import type { WindowInfo } from "../lib/tauri";
  import AppCard from "./AppCard.svelte";
  import EditorFooter from "./EditorFooter.svelte";
  import { deleteLibraryItem, findLibraryItem, saveLibraryItem, type Draft } from "../model/draft";
  import type { ApplicationTarget } from "../model/keymap";

  /** Add / edit an app in the library: name, identifier, path; can be picked from the list of open windows. */
  let {
    draft = $bindable(),
    itemId,
    onClose,
  }: { draft: Draft; itemId: string | null; onClose: (savedId: string | null) => void } = $props();
  // svelte-ignore state_referenced_locally
  const existing = findLibraryItem(draft, itemId);
  const target: ApplicationTarget | null =
    existing && "application" in existing.action ? existing.action.application._0 : null;
  let name = $state(existing?.name ?? "");
  let cls = $state(target?.bundleIdentifier ?? "");
  let path = $state(target?.path ?? "");
  const windows = openWindows();
  let problems = $state<string[]>([]);
  let blockedBy = $state<string[]>([]);
  // What `bundleIdentifier` and `path` mean depends on the system, see docs/03-config-format.md.
  const FIELDS = {
    linux: { id: t("WM_CLASS"), idExample: "google-chrome", pathExample: "/usr/bin/google-chrome" },
    macos: {
      id: t("Bundle ID"),
      idExample: "com.google.Chrome",
      pathExample: "/Applications/Google Chrome.app",
    },
    windows: {
      id: t("Program name"),
      idExample: "chrome",
      pathExample: "C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe",
    },
  }[platform()];

  function pick(w: WindowInfo) {
    cls = w.class;
    if (!path) path = w.exe;
    // Window titles are often long; Rust limits library item names to 80 characters.
    if (!name.trim()) name = windowName(w, 80);
  }
  function save() {
    const p: string[] = [];
    if (!name.trim()) p.push(t("Name is required"));
    else if ([...name.trim()].length > 80) p.push(t("Name must be 80 characters or fewer"));
    if (!cls.trim() && !path.trim()) p.push(t("Fill in {field} or the path", { field: FIELDS.id }));
    problems = p;
    if (p.length) return;
    const target = { bundleIdentifier: cls.trim(), path: path.trim(), name: name.trim() };
    const saved = saveLibraryItem(draft, existing, "application", name, {
      application: { _0: target },
    });
    if (!saved) {
      problems = [t("At most 16 apps")];
      return;
    }
    draft = saved.draft;
    onClose(saved.id);
  }
  function remove() {
    if (!existing) return;
    const r = deleteLibraryItem(draft, existing.id);
    if (r.blockedBy.length) {
      blockedBy = r.blockedBy;
      return;
    }
    draft = r.draft;
    onClose(null);
  }
</script>

<div
  class="backdrop"
  role="presentation"
  onmousedown={(e) => {
    if (e.target === e.currentTarget) onClose(null);
  }}
>
  <div
    class="dialog"
    role="dialog"
    aria-modal="true"
    use:modal={() => onClose(null)}
    aria-label={existing ? t("Edit app") : t("Add app")}
  >
    <h3>{existing ? t("Edit app") : t("Add app")}</h3>
    <label><span>{t("Name")}</span><input data-role="app-name" bind:value={name} /></label>
    <label>
      <span>{FIELDS.id}</span><input
        data-role="app-class"
        bind:value={cls}
        placeholder={FIELDS.idExample}
      />
    </label>
    <label>
      <span>{t("Path")}</span><input
        data-role="app-path"
        bind:value={path}
        placeholder={FIELDS.pathExample}
      />
    </label>
    <div class="windows">
      <div class="muted">
        {t("Pick from open windows")}{#if windows.error}{colon()}{windows.error}{/if}
      </div>
      <div class="list">
        {#each windows.list as w (w.class)}
          <AppCard
            name={w.title || w.class}
            id={w.class}
            data-window={w.class}
            onclick={() => pick(w)}
          />
        {/each}
        {#if !windows.list.length && !windows.error}<span class="muted">
            {t("No windows found")}
          </span>{/if}
      </div>
    </div>
    <EditorFooter
      {problems}
      {blockedBy}
      deleteLabel={t("Delete")}
      onDelete={existing ? remove : undefined}
      onCancel={() => onClose(null)}
      onDone={save}
    />
  </div>
</div>

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    z-index: 50;
    display: flex;
    align-items: center;
    justify-content: center;
    background: var(--scrim);
  }
  .dialog {
    display: flex;
    flex-direction: column;
    gap: var(--s-3);
    width: 576px;
    max-width: calc(100vw - 2 * var(--s-5));
    padding: var(--s-5);
    background: var(--popover);
    border-radius: var(--r-lg);
    box-shadow: var(--shadow-pop);
  }
  h3 {
    margin-bottom: var(--s-1);
  }
  label {
    display: grid;
    grid-template-columns: 112px 1fr;
    align-items: center;
    gap: var(--s-3);
    font-size: var(--fs-control);
  }
  .windows {
    margin: var(--s-3) 0;
    font-size: var(--fs-control);
  }
  /* The padding keeps the edges of the tiles inside the scrolled area. */
  .list {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: var(--s-2);
    max-height: 180px;
    margin-top: var(--s-2);
    padding-bottom: var(--s-half);
    overflow: auto;
  }
  .list :global(.app) {
    width: 100%;
  }
</style>
