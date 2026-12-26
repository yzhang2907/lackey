<script lang="ts">
  /** Slider from 0 to `max`, with the value next to it as a percentage. */
  let {
    value,
    max,
    label,
    onInput,
  }: {
    value: number;
    max: number;
    label: string;
    /** Called on every step of a drag. */
    onInput: (value: number) => void;
  } = $props();
  const percent = $derived(`${Math.round((value / max) * 100)}%`);
</script>

<span class="slider">
  <input
    type="range"
    min="0"
    {max}
    aria-label={label}
    aria-valuetext={percent}
    {value}
    style:--part={value / max}
    oninput={(e) => onInput(Number(e.currentTarget.value))}
  />
  <output>{percent}</output>
</span>

<style>
  .slider {
    display: flex;
    align-items: center;
    gap: var(--s-3);
  }
  output {
    width: 4.5ch;
    font-size: var(--fs-control);
    font-variant-numeric: tabular-nums;
    text-align: right;
  }
  input {
    appearance: none;
    flex: 1;
    min-width: 0;
    padding: 0;
    background: none;
    box-shadow: none;
    cursor: pointer;
  }
  /* The filled part ends under the middle of the 16px thumb. */
  input::-webkit-slider-runnable-track {
    --end: calc(8px + var(--part) * (100% - 16px));
    height: var(--s-1);
    border-radius: var(--r-full);
    background: linear-gradient(
      to right,
      var(--own, var(--accent)) var(--end),
      var(--switch-off) var(--end)
    );
  }
  input::-webkit-slider-thumb {
    appearance: none;
    width: 16px;
    height: 16px; /* stylelint-disable-line declaration-property-value-disallowed-list -- the thumb */
    margin-top: -6px; /* stylelint-disable-line declaration-property-value-disallowed-list -- centres it on the track */
    border-radius: 50%;
    background: var(--thumb);
    box-shadow:
      0 0 0 1px var(--control-line),
      0 1px 0 1px var(--control-lip);
  }
</style>
