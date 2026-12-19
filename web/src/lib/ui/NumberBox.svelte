<!-- A box for a number (110 px, figures of one width). arrows: two small arrows at its right (Adjust the target's
     boxes), not in the Tab order, that step it while held with the left button: onstep(1) or onstep(-1); off with
     the box (disabled). What a step does, the limits, the keys and the wheel are the forms' (lib\forms). -->
<script lang="ts" module>
  /** A held arrow steps again after this long, then this often (ms). */
  export const REPEAT_DELAY_MS = 300;
  export const REPEAT_MS = 100;
</script>

<script lang="ts">
  import { onDestroy } from "svelte";
  import type { HTMLInputAttributes } from "svelte/elements";
  import Icon from "./Icon.svelte";
  import { tip } from "./tooltip";
  import { readerName } from "./words";

  interface Props extends Omit<HTMLInputAttributes, "class" | "value" | "size"> {
    value?: string;
    name?: string;
    placeholder?: string;
    bad?: string;
    tooltip?: string;
    width?: number;
    arrows?: boolean;
    onstep?: (direction: 1 | -1) => void;
    el?: HTMLInputElement;
  }
  let {
    value = $bindable(""),
    name,
    placeholder = "",
    bad = "",
    tooltip,
    width = 110,
    arrows = false,
    onstep,
    disabled = false,
    el = $bindable(),
    ...rest
  }: Props = $props();

  const label = $derived(name ?? (placeholder ? readerName(placeholder) : undefined));
  let repeat: ReturnType<typeof setTimeout> | undefined;

  function hold(direction: 1 | -1, e: PointerEvent) {
    if (e.button !== 0 || disabled) return; // (Qt's arrows answer the left button only)
    e.preventDefault(); // (the box keeps the focus)
    stop();
    onstep?.(direction);
    const again = () => {
      onstep?.(direction);
      repeat = setTimeout(again, REPEAT_MS);
    };
    repeat = setTimeout(again, REPEAT_DELAY_MS);
  }

  function stop() {
    clearTimeout(repeat);
    repeat = undefined;
  }

  // (a held arrow is let go when the box turns off or its arrows are taken away, and the repeat ends with the box: no
  // release ever reaches an arrow that is gone)
  $effect(() => {
    if (disabled || !arrows) stop();
  });
  onDestroy(stop);
</script>

<span class="numberbox" style:width={`${width}px`}>
  <input
    bind:this={el}
    bind:value
    type="text"
    inputmode="decimal"
    class={["textbox", "number", bad && "bad"]}
    class:with-steps={arrows}
    {placeholder}
    aria-label={label}
    aria-invalid={bad ? "true" : undefined}
    spellcheck="false"
    {disabled}
    use:tip={bad || tooltip}
    {...rest}
  />
  {#if arrows}
    <span class="steps">
      <button
        type="button"
        tabindex="-1"
        {disabled}
        aria-label={`${label ?? ""} higher`.trim()}
        use:tip={"Increase (or press ↑)"}
        onpointerdown={(e) => hold(1, e)}
        onpointerup={stop}
        onpointerleave={stop}
        onpointercancel={stop}><Icon name="chevron_up" /></button
      >
      <button
        type="button"
        tabindex="-1"
        {disabled}
        aria-label={`${label ?? ""} lower`.trim()}
        use:tip={"Decrease (or press ↓)"}
        onpointerdown={(e) => hold(-1, e)}
        onpointerup={stop}
        onpointerleave={stop}
        onpointercancel={stop}><Icon name="chevron_down" /></button
      >
    </span>
  {/if}
</span>

<style>
  .number {
    font-variant-numeric: tabular-nums;
  }
  .numberbox > .number:not(.with-steps) {
    padding-right: 10px;
  }
</style>
