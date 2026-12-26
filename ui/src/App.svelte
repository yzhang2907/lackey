<script lang="ts">
  import { onMount, tick } from "svelte";
  import Icon from "./components/Icon.svelte";
  import TopBar from "./components/TopBar.svelte";
  import Keymap from "./pages/Keymap.svelte";
  import Lights from "./pages/Lights.svelte";
  import Settings from "./pages/Settings.svelte";
  import HaloEditor from "./pages/HaloEditor.svelte";
  import MacroEditor from "./pages/MacroEditor.svelte";
  import { api, subscribe, type UiSnapshot } from "./lib/tauri";
  import { lang, t } from "./lib/i18n";
  import {
    initialDraft,
    loadSaved,
    assignAction,
    select,
    unsavedParts,
    type Draft,
    type Selection,
  } from "./model/draft";

  let page = $state<"keymap" | "lights" | "settings" | "halo" | "macro">("keymap");
  // Halo / macro editor: remember which gesture it was opened from, and assign a newly created item back to it.
  let editing = $state<{
    kind: "halo" | "macro";
    id: string | null;
    wasNew: boolean;
    returnTo: Selection;
  } | null>(null);
  function openHalo(id: string | null) {
    editing = { kind: "halo", id, wasNew: id === null, returnTo: draft.selection };
    page = "halo";
  }
  function openMacro(id: string | null) {
    editing = { kind: "macro", id, wasNew: id === null, returnTo: draft.selection };
    page = "macro";
  }
  function closeEditor(savedId: string | null) {
    if (editing?.wasNew && savedId) {
      const action =
        editing.kind === "halo" ? { halo: { _0: savedId } } : { library: { _0: savedId } };
      draft = assignAction(select(draft, editing.returnTo), action);
    }
    editing = null;
    page = "keymap";
  }
  let snapshot = $state<UiSnapshot | null>(null);
  let draft = $state<Draft>(initialDraft());
  let langTick = $state(0);
  let activeLayers = $state<number[]>([]);
  // The backend's latest error: lastError from the snapshot, or an error event newer than the snapshot. Once dismissed, the same one stays hidden until a new error event arrives.
  let dismissedError = $state<string | null>(null);
  // Error events are kept separately, so one is not lost or overwritten when it arrives before the first snapshot, or when a poll sent before the event returns late.
  let eventError = $state<string | null>(null);
  let errorSeq = 0;
  // Snapshot requests are numbered in the order they are sent; a slow old one that returns late is dropped instead of overwriting a newer snapshot.
  let snapshotSeq = 0;
  let appliedSnapshotSeq = 0;
  const currentError = $derived(eventError ?? snapshot?.lastError ?? null);
  const shownError = $derived(
    currentError && currentError !== dismissedError ? currentError : null,
  );

  // Keymap requests are numbered too: a slow old request must not overwrite a new keymap with an old one. With unsaved changes, loadSaved only updates `saved` and leaves the draft alone.
  let keymapSeq = 0;
  let appliedKeymapSeq = 0;
  async function loadKeymap() {
    const request = ++keymapSeq;
    const map = await api.getKeymap();
    if (request < appliedKeymapSeq) return;
    appliedKeymapSeq = request;
    draft = loadSaved(draft, map);
  }

  async function refresh() {
    const seq = errorSeq;
    const request = ++snapshotSeq;
    try {
      const s = await api.snapshot();
      if (request > appliedSnapshotSeq) {
        appliedSnapshotSeq = request;
        // No new error event since the request was sent, so this snapshot is newer than the event and wins.
        if (seq === errorSeq) eventError = null;
        snapshot = s;
        activeLayers = s.activeLayers ?? [];
      }
    } catch (e) {
      console.error(e);
    }
    // The keymap comes from the config file, whether or not the receiver is online: it must be editable offline too.
    if (!draft.map)
      try {
        await loadKeymap();
      } catch {
        /* no keymap yet (waiting for the receiver); try again next time */
      }
  }
  onMount(() => {
    refresh();
    const timer = setInterval(refresh, 2000);
    // Save the UI language to settings.json, which the tray menu and notifications follow (a failure is only logged and does not affect the UI).
    const syncLang = () => {
      api.setSettings({ lang: lang() }).catch((e) => console.error(e));
    };
    const relang = () => {
      langTick++;
      syncLang();
    };
    syncLang();
    window.addEventListener("lackey-lang", relang);
    let un: (() => void) | undefined;
    subscribe((e) => {
      // keymapChanged: device keys that could only be read once the key unit woke up, or a keymap that was just saved.
      if (e.kind === "connected" || e.kind === "keymapChanged")
        loadKeymap().catch((err) => console.error(err));
      if (e.kind === "layers") activeLayers = e.active;
      // Tray menu / notification click: switch to the Settings page and scroll to the "Updates" section.
      if (e.kind === "showUpdates") {
        editing = null;
        page = "settings";
        tick().then(() => document.getElementById("updates")?.scrollIntoView());
      }
      // Don't wait for the next poll: show it right away, even if the same text was dismissed before.
      if (e.kind === "error") {
        errorSeq++;
        eventError = e.text;
        dismissedError = null;
      }
    }).then((u) => {
      un = u;
    });
    return () => {
      clearInterval(timer);
      window.removeEventListener("lackey-lang", relang);
      un?.();
    };
  });
</script>

{#key langTick}
  <div class="app">
    <TopBar
      page={page === "halo" || page === "macro" ? "keymap" : page}
      {snapshot}
      unsaved={unsavedParts(draft)}
      onNavigate={(p) => {
        editing = null;
        page = p;
      }}
    />
    {#if shownError}
      <div class="error" role="alert" data-role="backend-error">
        <span>{shownError}</span><button
          class="ghost small square"
          data-role="dismiss-error"
          aria-label={t("Dismiss")}
          title={t("Dismiss")}
          onclick={() => {
            dismissedError = shownError;
          }}
        >
          <Icon name="close" size={14} />
        </button>
      </div>
    {/if}
    <div class="view">
      {#if page === "keymap"}
        <Keymap bind:draft {activeLayers} onEditHalo={openHalo} onEditMacro={openMacro} />
      {:else if page === "lights"}
        <Lights bind:draft {snapshot} {activeLayers} />
      {:else if page === "halo"}
        <HaloEditor bind:draft haloId={editing?.id ?? null} onClose={closeEditor} />
      {:else if page === "macro"}
        <MacroEditor bind:draft itemId={editing?.id ?? null} onClose={closeEditor} />
      {:else}
        <Settings
          {snapshot}
          dirty={draft.dirty}
          onKeymapReplaced={(m) => {
            draft = loadSaved(initialDraft(), m);
          }}
        />
      {/if}
    </div>
  </div>
{/key}

<style>
  /* The top bar is fixed; page content scrolls inside .view (the Keymap page also fixes its stage and
     scrolls only the keycode palette). */
  .app {
    display: flex;
    flex-direction: column;
    height: 100vh; /* stylelint-disable-line declaration-property-value-disallowed-list -- the window */
  }
  .error {
    display: flex;
    flex: none;
    align-items: center;
    gap: var(--s-3);
    padding: var(--s-2) var(--s-5);
    background: var(--bad-soft);
    color: var(--bad);
    font-size: var(--fs-control);
  }
  .error span {
    flex: 1;
    min-width: 0;
    overflow-wrap: anywhere;
  }
  .view {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-height: 0;
    overflow: auto;
  }
</style>
