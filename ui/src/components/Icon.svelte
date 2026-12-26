<script lang="ts">
  import { ICONS, type IconName } from "../lib/icons";

  /** An icon in the text color. */
  let { name, size = 16 }: { name: IconName; size?: number } = $props();
</script>

<svg
  class="icon"
  width={size}
  height={size}
  viewBox="0 0 256 256"
  fill="currentColor"
  aria-hidden="true"
>
  {@html ICONS[name]}
</svg>

<style>
  .icon {
    display: inline-block;
    vertical-align: -3px;
    flex: none;
  }
</style>
