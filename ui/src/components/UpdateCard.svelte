<script lang="ts">
  import { onMount } from "svelte";
  import { t, colon } from "../lib/i18n";
  import { api, subscribeUpdate, type UpdateState } from "../lib/tauri";

  /** The "Updates" section of the Settings page: current version, auto-check switch, check / install buttons and a status line. Rust owns the state (read once on mount, then pushed through a subscription). */
  let us = $state<UpdateState>({ state: "idle" });
  let version = $state("—");
  let autoCheck = $state(true);
  let err = $state("");
  /** "Download and install" was clicked and the call has not finished: the button is disabled at once, without waiting for Rust to push the download state, so repeated clicks send only one call. */
  let starting = $state(false);

  const busy = $derived(
    starting || us.state === "checking" || us.state === "downloading" || us.state === "installing",
  );
  /** Bytes → MB, with one decimal. */
  const mb = (n: number) => (n / 1048576).toFixed(1);
  const progress = (s: Extract<UpdateState, { state: "downloading" }>) =>
    s.total != null && s.total > 0
      ? `${mb(s.downloaded)} / ${mb(s.total)} MB`
      : `${mb(s.downloaded)} MB`;

  onMount(() => {
    let un: (() => void) | undefined;
    let gone = false;
    api
      .snapshot()
      .then((s) => {
        version = s.version;
      })
      .catch(() => {});
    api
      .getSettings()
      .then((s) => {
        autoCheck = s.updates.autoCheck;
      })
      .catch(() => {});
    // Subscribe first, then read the current state once, so no push is missed in between; once a push has arrived, an old reading that returns later does not overwrite it.
    let pushed = false;
    subscribeUpdate((s) => {
      pushed = true;
      us = s;
    }).then((u) => {
      if (gone) u();
      else un = u;
    });
    api
      .updateStatus()
      .then((s) => {
        if (!pushed) us = s;
      })
      .catch((e) => {
        err = String(e);
      });
    return () => {
      gone = true;
      un?.();
    };
  });

  async function check() {
    err = "";
    try {
      us = await api.checkUpdate();
    } catch (e) {
      err = String(e);
    }
  }
  /** On failure Rust has already put the state back to "New version available" (the button returns and can be used to retry), so the reason is shown only once, in the error line below. */
  async function install() {
    err = "";
    starting = true;
    try {
      await api.installUpdate();
    } catch (e) {
      err = String(e);
    } finally {
      starting = false;
    }
  }
  async function toggleAuto(e: Event) {
    const want = (e.target as HTMLInputElement).checked;
    try {
      autoCheck = (await api.setSettings({ updates: { autoCheck: want } })).updates.autoCheck;
      err = "";
    } catch (x) {
      // With one-way binding Svelte does not touch the DOM when autoCheck is unchanged, so set the checkbox back explicitly.
      autoCheck = !want;
      (e.target as HTMLInputElement).checked = autoCheck;
      err = String(x);
    }
  }
</script>

<h3>{t("Updates")}</h3>
<div class="row">
  <span class="k">{t("Current version")}</span><span class="v mono">{version}</span>
</div>
{#if us.state === "unsupported" && us.reason === "disabled"}
  <div class="row">
    <span class="k"></span><span class="h st" data-role="update-status">
      {t("Lackey does not look for updates yet")}
    </span>
  </div>
{:else}
  <div class="row">
    <span class="k">{t("Check for updates automatically")}</span><span class="v">
      <input
        class="switch"
        type="checkbox"
        data-role="auto-check"
        aria-label={t("Check for updates automatically")}
        checked={autoCheck}
        onchange={toggleAuto}
      />
    </span>
  </div>
  <div class="row">
    <span class="k"></span>
    <span class="v">
      <button
        data-role="check-update"
        disabled={busy || us.state === "unsupported"}
        onclick={check}
      >
        {t("Check for updates")}
      </button>
    </span>
    <span class="h st" data-role="update-status">
      {#if us.state === "unsupported"}{us.reason === "fromSource"
          ? t("Running from source; updates are not automatic")
          : t("Automatic updates are not supported for this install type")}
      {:else if us.state === "checking"}{t("Checking…")}
      {:else if us.state === "upToDate"}{t("You're up to date")}
      {:else if us.state === "available"}{t("New version available")}{colon()}<span class="mono">
          {us.version}
        </span>
      {:else if us.state === "downloading"}{t("Downloading")}
        <span class="mono">{progress(us)}</span>
      {:else if us.state === "installing"}{t("Installing…")}
      {:else if us.state === "error"}<span class="bad">{us.message}</span>{/if}
    </span>
  </div>
{/if}
{#if us.state === "available"}
  <div class="row">
    <span class="k"></span><span class="v">
      <button
        data-role="release-notes"
        onclick={() => {
          if (us.state === "available")
            api.openReleaseNotes(us.version).catch((e) => {
              err = String(e);
            });
        }}
      >
        {t("Release notes")}
      </button>
      <button data-role="install-update" disabled={busy} onclick={install}>
        {t("Download and install")}
      </button>
    </span>
  </div>
{/if}
{#if err}<div class="row"><span class="k"></span><span class="h bad">{err}</span></div>{/if}

<style>
  /* Same row styles as the Settings page cards (those styles are scoped to Settings, so the few needed ones are repeated here). */
  h3 {
    margin: 0 0 6px;
    font-size: 16px;
    font-weight: 600;
  }
  .row {
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 6px 0;
  }
  .k {
    width: 140px;
    color: var(--text-2);
  }
  .v {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .h {
    color: var(--muted);
    font-size: 12px;
    margin-left: auto;
    max-width: 60%;
    text-align: right;
    overflow-wrap: anywhere;
  }
  .st {
    font-size: 13px;
  }
  .mono {
    font-family: var(--mono);
    font-size: 13px;
    font-variant-numeric: tabular-nums;
  }
  .bad {
    color: var(--bad);
  }
  .switch {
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
  .switch::after {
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
  .switch:checked {
    background: var(--accent);
  }
  .switch:checked::after {
    left: 18px;
    background: var(--accent-text);
  }
  .v > button {
    background: transparent;
    box-shadow: inset 0 0 0 1px var(--line-strong);
    padding: 5px 12px;
    font-size: 13px;
    white-space: nowrap;
  }
  .v > button:hover:not(:disabled) {
    background: var(--card-on);
  }
</style>
