<script lang="ts">
  import { onMount } from "svelte";
  import { t, colon } from "../lib/i18n";
  import { api, subscribeUpdate, type UpdateState } from "../lib/tauri";
  import SettingRow from "./SettingRow.svelte";
  import Switch from "./Switch.svelte";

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
  async function setAuto(want: boolean) {
    try {
      autoCheck = (await api.setSettings({ updates: { autoCheck: want } })).updates.autoCheck;
      err = "";
    } catch (x) {
      err = String(x);
    }
  }
  function openNotes() {
    if (us.state !== "available") return;
    api.openReleaseNotes(us.version).catch((e) => {
      err = String(e);
    });
  }
</script>

<h3>{t("Updates")}</h3>
<SettingRow label={t("Current version")}><span class="mono">{version}</span></SettingRow>
{#if us.state === "unsupported" && us.reason === "disabled"}
  <SettingRow>
    <span class="status" data-role="update-status">
      {t("Lackey does not look for updates yet")}
    </span>
  </SettingRow>
{:else}
  <SettingRow label={t("Check for updates automatically")}>
    <Switch
      role="auto-check"
      label={t("Check for updates automatically")}
      checked={autoCheck}
      onChange={setAuto}
    />
  </SettingRow>
  <SettingRow>
    <button
      class="outline"
      data-role="check-update"
      disabled={busy || us.state === "unsupported"}
      onclick={check}
    >
      {t("Check for updates")}
    </button>
    <span class="status" data-role="update-status">
      {#if us.state === "unsupported"}
        {us.reason === "fromSource"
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
  </SettingRow>
{/if}
{#if us.state === "available"}
  <SettingRow>
    <button class="outline" data-role="release-notes" onclick={openNotes}>
      {t("Release notes")}
    </button>
    <button class="outline" data-role="install-update" disabled={busy} onclick={install}>
      {t("Download and install")}
    </button>
  </SettingRow>
{/if}
{#if err}<SettingRow error={err} />{/if}

<style>
  h3 {
    margin: 0 0 6px;
    font-size: 16px;
    font-weight: 600;
  }
  .status {
    color: var(--muted);
    font-size: 13px;
    overflow-wrap: anywhere;
  }
  .mono {
    font-family: var(--mono);
    font-size: 13px;
    font-variant-numeric: tabular-nums;
  }
  .bad {
    color: var(--bad);
  }
</style>
