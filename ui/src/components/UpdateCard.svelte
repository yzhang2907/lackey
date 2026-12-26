<script lang="ts">
  import { onMount } from "svelte";
  import { t, colon } from "../lib/i18n";
  import { api, subscribeUpdate, type UpdateState } from "../lib/tauri";
  import SettingRow from "./SettingRow.svelte";
  import SettingSection from "./SettingSection.svelte";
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

  const status = $derived.by(() => {
    switch (us.state) {
      case "unsupported":
        return us.reason === "disabled"
          ? t("Lackey does not look for updates yet")
          : us.reason === "fromSource"
            ? t("Running from source; updates are not automatic")
            : t("Automatic updates are not supported for this install type");
      case "checking":
        return t("Checking…");
      case "upToDate":
        return t("You're up to date");
      case "downloading":
        return `${t("Downloading")} ${progress(us)}`;
      case "installing":
        return t("Installing…");
      default:
        return "";
    }
  });
  const off = $derived(us.state === "unsupported" && us.reason === "disabled");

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

<SettingSection title={t("Updates")} id="updates">
  <SettingRow
    label={t("Current version")}
    hint={status}
    error={err || (us.state === "error" ? us.message : "")}
  >
    <span class="mono">{version}</span>
    {#if !off}
      <button
        data-role="check-update"
        disabled={busy || us.state === "unsupported"}
        onclick={check}
      >
        {t("Check for updates")}
      </button>
    {/if}
  </SettingRow>
  {#if us.state === "available"}
    <SettingRow label={`${t("New version available")}${colon()}${us.version}`}>
      <button data-role="release-notes" onclick={openNotes}>{t("Release notes")}</button>
      <button class="primary" data-role="install-update" disabled={busy} onclick={install}>
        {t("Download and install")}
      </button>
    </SettingRow>
  {/if}
  {#if !off}
    <SettingRow label={t("Check for updates automatically")}>
      <Switch
        role="auto-check"
        label={t("Check for updates automatically")}
        checked={autoCheck}
        onChange={setAuto}
      />
    </SettingRow>
  {/if}
</SettingSection>

<style>
  .mono {
    margin-right: var(--s-2);
    font-size: var(--fs-control);
  }
</style>
