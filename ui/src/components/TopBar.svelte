<script lang="ts">
  import { t } from "../lib/i18n";
  import type { UiSnapshot } from "../lib/tauri";
  import Icon from "./Icon.svelte";
  let {
    page,
    snapshot,
    dirty,
    onNavigate,
  }: {
    page: "keymap" | "settings";
    snapshot: UiSnapshot | null;
    dirty: boolean;
    onNavigate: (p: "keymap" | "settings") => void;
  } = $props();
  const status = $derived(
    !snapshot
      ? t("Disconnected")
      : !snapshot.connected
        ? t("Disconnected")
        : snapshot.paused
          ? t("Idle, using the device's own keys")
          : snapshot.online === false
            ? t("Key unit asleep or off")
            : t("Connected"),
  );
  const ok = $derived(!!snapshot?.connected && snapshot.online !== false && !snapshot.paused);
</script>

<header>
  <div class="logo">
    <!-- Halo logo: a ring with a centre dot, not a menu button. -->
    <svg width="18" height="18" viewBox="0 0 18 18" aria-hidden="true">
      <circle cx="9" cy="9" r="6.5" fill="none" stroke="var(--accent)" stroke-width="2" /><circle
        cx="9"
        cy="9"
        r="2"
        fill="var(--accent)"
      />
    </svg>
    Lackey
  </div>
  <nav>
    <button class:on={page === "keymap"} onclick={() => onNavigate("keymap")}>
      <Icon name="keyboard" />
      {t("Keymap")}<i class="dot" class:show={dirty} title={dirty ? t("Unsaved") : ""}></i>
    </button>
    <button class:on={page === "settings"} onclick={() => onNavigate("settings")}>
      <Icon name="settings" />
      {t("Settings")}
    </button>
  </nav>
  <div class="status">
    <div class="state" class:ok>{status}</div>
    {#if snapshot?.battery?.[0] != null}<div>
        <Icon name="battery" size={15} level={snapshot.battery[0]} />
        {snapshot.battery[0]}%
      </div>{/if}
  </div>
</header>

<style>
  header {
    display: flex;
    align-items: center;
    padding: 12px 22px;
    border-bottom: 1px solid var(--line);
  }
  .logo {
    font-weight: 700;
    display: flex;
    align-items: center;
    gap: 8px;
    user-select: none;
  }
  nav {
    margin: 0 auto;
    display: flex;
    gap: 24px;
  }
  nav button {
    background: none;
    padding: 6px 2px;
    display: inline-flex;
    align-items: center;
    gap: 6px;
    color: var(--muted);
    border-radius: 0;
    border-bottom: 2px solid transparent;
    position: relative;
  }
  nav button:hover {
    background: none;
    color: var(--text);
  }
  nav button.on {
    color: var(--text);
    border-bottom-color: var(--accent);
  }
  /* Always takes up space and only toggles visibility, so the navigation width does not jump between dirty and clean. */
  .dot {
    display: inline-block;
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--accent);
    vertical-align: 2px;
    visibility: hidden;
  }
  .dot.show {
    visibility: visible;
  }
  .status {
    text-align: right;
    font-size: 13px;
    color: var(--muted);
    line-height: 1.3;
  }
  /* Connected is the normal state and stays grey; only the dot is green. Anything else is amber. */
  .state {
    color: var(--warn);
  }
  .state.ok {
    color: inherit;
  }
  .state::before {
    content: "";
    display: inline-block;
    width: 7px;
    height: 7px;
    margin-right: 6px;
    border-radius: 50%;
    background: currentColor;
    vertical-align: 1px;
  }
  .state.ok::before {
    background: var(--ok);
  }
</style>
