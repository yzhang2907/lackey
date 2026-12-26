<script lang="ts">
  import { t, type Key } from "../lib/i18n";
  import type { UiSnapshot } from "../lib/tauri";
  import { batteryIcon, type IconName } from "../lib/icons";
  import Icon from "./Icon.svelte";
  type Tab = "keymap" | "lights" | "settings";
  let {
    page,
    snapshot,
    unsaved,
    onNavigate,
  }: {
    page: Tab;
    snapshot: UiSnapshot | null;
    /** Which tabs have unsaved changes. */
    unsaved: { [tab in Tab]?: boolean };
    onNavigate: (p: Tab) => void;
  } = $props();
  const TABS: { id: Tab; name: Key; icon: IconName }[] = [
    { id: "keymap", name: "Keymap", icon: "keyboard" },
    { id: "lights", name: "Lights", icon: "lights" },
    { id: "settings", name: "Settings", icon: "settings" },
  ];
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
    <!-- The app icon without its plate: the knob above the three keys. -->
    <svg width="22" height="22" viewBox="0 0 64 64" aria-hidden="true">
      <circle cx="32" cy="21" r="17" fill="var(--knob)" />
      <rect x="6" y="44" width="15" height="15" rx="3.6" fill="var(--top-key)" />
      <rect x="24.5" y="44" width="15" height="15" rx="3.6" fill="var(--middle-key)" />
      <rect x="43" y="44" width="15" height="15" rx="3.6" fill="var(--bottom-key)" />
    </svg>
    Lackey
  </div>
  <nav>
    {#each TABS as { id, name, icon }}
      <button
        class="bare"
        class:on={page === id}
        aria-current={page === id ? "page" : undefined}
        onclick={() => onNavigate(id)}
      >
        <Icon name={icon} />
        {t(name)}
        {#if unsaved[id]}<i class="dot" title={t("Unsaved")}></i>{/if}
      </button>
    {/each}
  </nav>
  <div class="status">
    <div class="state" class:ok>{status}</div>
    {#if snapshot?.battery?.[0] != null}<div>
        <Icon name={batteryIcon(snapshot.battery[0])} />
        {snapshot.battery[0]}%
      </div>{/if}
  </div>
</header>

<style>
  header {
    display: grid;
    flex: none;
    grid-template-columns: 1fr auto 1fr;
    align-items: center;
    height: var(--h-bar);
    padding: 0 var(--s-5);
    border-bottom: 1px solid var(--line);
  }
  .logo {
    display: flex;
    align-items: center;
    gap: var(--s-2);
    font: var(--font-brand);
    user-select: none;
  }
  nav {
    display: flex;
    gap: var(--s-5);
    align-self: stretch;
  }
  /* As high as the bar, so that the mark of the open page sits on its edge. */
  nav button {
    position: relative;
    display: inline-flex;
    align-items: center;
    gap: var(--s-2);
    padding: 0 var(--s-1);
    border-radius: 0;
    color: var(--muted);
  }
  nav button:hover {
    color: var(--text);
  }
  nav button.on {
    color: var(--text);
    box-shadow: inset 0 -2px 0 var(--accent);
  }
  .dot,
  .state::before {
    flex: none;
    width: 7px;
    height: 7px; /* stylelint-disable-line declaration-property-value-disallowed-list -- a dot */
    border-radius: 50%;
    background: var(--accent);
  }
  /* In the gap between two tabs, so the navigation does not move when it appears. */
  .dot {
    position: absolute;
    left: calc(100% + var(--s-half));
  }
  .status {
    display: flex;
    justify-content: flex-end;
    gap: var(--s-4);
    font-size: var(--fs-control);
    color: var(--muted);
  }
  .status > div {
    display: flex;
    align-items: center;
    gap: var(--s-2);
  }
  /* Connected is the normal state and stays grey; only the dot is green. Anything else is amber. */
  .status .state {
    color: var(--warn);
  }
  .status .state.ok {
    color: inherit;
  }
  .state::before {
    content: "";
    background: currentColor;
  }
  .state.ok::before {
    background: var(--ok);
  }
</style>
