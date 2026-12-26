<script lang="ts">
  /** A set of 16px line icons (stroke currentColor), replacing scattered emoji and text symbols. */
  let { name, size = 16, level }: { name: string; size?: number; level?: number | null } = $props();
  const sw = 1.75;
</script>

<svg
  class="icon"
  width={size}
  height={size}
  viewBox="0 0 24 24"
  fill="none"
  stroke="currentColor"
  stroke-width={sw}
  stroke-linecap="round"
  stroke-linejoin="round"
  aria-hidden="true"
>
  {#if name === "keyboard"}
    <rect x="2" y="6" width="20" height="12" rx="2" /><path
      d="M6 10h.01M10 10h.01M14 10h.01M18 10h.01M7 14h10"
    />
  {:else if name === "settings"}
    <path d="M3 7h9M18 7h3M3 17h3M12 17h9" /><circle cx="15" cy="7" r="3" /><circle
      cx="9"
      cy="17"
      r="3"
    />
  {:else if name === "lights"}
    <path
      d="M9 18h6M10 21.5h4M12 2.5a6.5 6.5 0 0 0-4 11.6c.7.6 1 1.2 1 1.9h6c0-.7.3-1.3 1-1.9a6.5 6.5 0 0 0-4-11.6z"
    />
  {:else if name === "brightness"}
    <circle cx="12" cy="12" r="4" /><path
      d="M12 2v2M12 20v2M2 12h2M20 12h2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4"
    />
  {:else if name === "battery"}
    <rect x="2" y="7" width="18" height="10" rx="2" /><path d="M22 10v4" />
    {#if level != null}<rect
        x="4"
        y="9"
        width={Math.max(1, 14 * Math.min(1, Math.max(0, level / 100)))}
        height="6"
        rx="1"
        fill="currentColor"
        stroke="none"
      />{/if}
  {:else if name === "star" || name === "common"}
    <path d="m12 3 2.7 5.8 6.3.7-4.7 4.3 1.3 6.2L12 16.9 6.4 20l1.3-6.2L3 9.5l6.3-.7z" />
  {:else if name === "letters"}
    <text
      x="12"
      y="16.5"
      text-anchor="middle"
      font-size="13"
      font-weight="600"
      fill="currentColor"
      stroke="none"
      font-family="inherit"
    >
      Aa
    </text>
  {:else if name === "fkeys"}
    <text
      x="12"
      y="16.5"
      text-anchor="middle"
      font-size="12"
      font-weight="600"
      fill="currentColor"
      stroke="none"
      font-family="inherit"
    >
      F1
    </text>
  {:else if name === "keypad"}
    <path
      d="M6 6h.01M12 6h.01M18 6h.01M6 12h.01M12 12h.01M18 12h.01M6 18h.01M12 18h.01M18 18h.01"
      stroke-width="3"
    />
  {:else if name === "mouse"}
    <rect x="7" y="2" width="10" height="20" rx="5" /><path d="M12 2v7" />
  {:else if name === "combo"}
    <path d="M15 6v12a3 3 0 1 0 3-3H6a3 3 0 1 0 3 3V6a3 3 0 1 0-3 3h12a3 3 0 1 0-3-3" />
  {:else if name === "layer"}
    <path d="m12 3 9 5-9 5-9-5z" /><path d="m3 13 9 5 9-5" />
  {:else if name === "app" || name === "window"}
    <rect x="3" y="4" width="18" height="16" rx="3" /><path
      d="M3 9h18"
    />{#if name === "window"}<path d="M6.5 6.5h.01" stroke-width="3" />{/if}
  {:else if name === "macro"}
    <path d="M4 7h16M4 12h16M4 17h10" />
  {:else if name === "halo"}
    <circle cx="12" cy="12" r="8" /><circle
      cx="12"
      cy="12"
      r="2"
      fill="currentColor"
      stroke="none"
    />
  {:else if name === "clock"}
    <circle cx="12" cy="12" r="9" /><path d="M12 7v5l3 2" />
  {:else if name === "close"}
    <path d="M6 6l12 12M18 6 6 18" />
  {:else if name === "plus"}
    <path d="M12 5v14M5 12h14" />
  {:else if name === "edit"}
    <path d="M4 20h4L19 9l-4-4L4 16z" />
  {:else if name === "back"}
    <path d="M19 12H5M11 6l-6 6 6 6" />
  {:else if name === "up"}
    <path d="M12 19V5M6 11l6-6 6 6" />
  {:else if name === "down"}
    <path d="M12 5v14M6 13l6 6 6-6" />
  {:else if name === "chevron"}
    <path d="m6 9 6 6 6-6" />
  {:else if name === "turn-left"}
    <path d="M4 4v5h5M4.6 9A8 8 0 1 1 4 13" />
  {:else if name === "turn-right"}
    <path d="M20 4v5h-5M19.4 9A8 8 0 1 0 20 13" />
  {/if}
</svg>

<style>
  .icon {
    display: inline-block;
    vertical-align: -3px;
    flex: none;
  }
</style>
