<!-- A filter's gain slider, filled from 0 dB. A press on its track moves the thumb there, one on the thumb keeps its
     grip; a double-click: 0 dB; ↑ ↓ 0.1 dB, Page Up and Down 1 dB, the mouse wheel once
     it has the focus. -->
<script lang="ts">
  import { tip } from "../../../lib/ui/tooltip";
  import { down, gainText, notches, rounded, WHEEL_STEPS, within, type Limit } from "./values";

  interface Props {
    /** its filter's number */
    n: number;
    gain: number;
    top: number;
    limit: Limit;
    disabled: boolean;
    onslide: (gain: number) => void;
  }
  let { n, gain, top, limit, disabled, onslide }: Props = $props();

  /** Where its track begins and how long it is (px), and how near its thumb a press holds the thumb. */
  const TRACK = { top: 19, height: 156 };
  const REACH = 11;

  let el: HTMLDivElement;
  /** While held: how far from the thumb's middle. */
  let grip = $state<number | null>(null);
  const y = $derived(down(gain, top) * TRACK.height);
  const middle = TRACK.height / 2;

  const onScale = (db: number) => rounded(within(within(db, limit), { min: -top, max: top }), 1);

  /** (only when the thumb moves: a gain typed past the scale, its thumb at the end, stays as it was typed) */
  function slide(db: number): void {
    const v = onScale(db);
    if (!disabled && v !== onScale(gain)) onslide(v);
  }
  const step = (tenths: number) => slide(onScale(gain) + tenths / 10);

  const at = (e: PointerEvent) => e.clientY - el.getBoundingClientRect().top - TRACK.top;
  const slideTo = (place: number) => slide(top - (place / TRACK.height) * 2 * top);

  function press(e: PointerEvent): void {
    if (e.button !== 0 || disabled) return;
    // (the box left first: a value typed there is used before the slider's)
    el.focus({ preventScroll: true });
    el.setPointerCapture?.(e.pointerId);
    const from = at(e) - y;
    grip = Math.abs(from) <= REACH ? from : 0;
    if (!grip) slideTo(at(e));
  }
  function move(e: PointerEvent): void {
    if (grip === null) return;
    if (!e.buttons) grip = null;
    else slideTo(at(e) - grip);
  }

  let turned = 0;
  function wheel(e: WheelEvent): void {
    // (the page scrolls on over it: no value changes under a pointer that only passes)
    if (document.activeElement !== el) return;
    const by = notches(e);
    if (disabled || e.ctrlKey || !by) return;
    e.preventDefault();
    turned += by * WHEEL_STEPS;
    const steps = Math.trunc(turned);
    turned -= steps;
    if (steps) step(steps);
  }

  const KEYS: Record<string, number> = {
    ArrowUp: 1,
    ArrowRight: 1,
    ArrowDown: -1,
    ArrowLeft: -1,
    PageUp: 10,
    PageDown: -10,
    Home: -Infinity,
    End: Infinity,
  };
  function key(e: KeyboardEvent): void {
    if (!(e.key in KEYS) || e.ctrlKey || e.altKey || e.metaKey) return;
    e.preventDefault();
    step(KEYS[e.key]);
  }
</script>

<div
  bind:this={el}
  class={["slider", grip !== null && "held", disabled && "off"]}
  role="slider"
  tabindex={disabled ? -1 : 0}
  aria-label={`Filter ${n} gain slider`}
  aria-orientation="vertical"
  aria-valuemin={-top}
  aria-valuemax={top}
  aria-valuenow={gain}
  aria-valuetext={`${gainText(gain)} dB`}
  aria-disabled={disabled || undefined}
  use:tip={`Filter ${n} gain · double-click: 0 dB · arrow keys: ±0.1 dB`}
  data-own-focus
  data-guide={`filter-slider:${n}`}
  data-help="#sliders"
  onpointerdown={press}
  onpointermove={move}
  onpointerup={() => (grip = null)}
  onlostpointercapture={() => (grip = null)}
  ondblclick={() => slide(0)}
  onwheel={wheel}
  onkeydown={key}
>
  <span class="track" style:top={`${TRACK.top}px`} style:height={`${TRACK.height}px`}>
    <span class="fill" style:top={`${Math.min(y, middle)}px`} style:height={`${Math.abs(y - middle)}px`}></span>
    <span class="thumb" style:top={`${y}px`}></span>
  </span>
</div>

<style>
  .slider {
    position: relative;
    width: 32px;
    height: 100%;
    outline: none;
    touch-action: none;
    user-select: none;
  }
  .track {
    position: absolute;
    left: 50%;
    width: 3px;
    margin-left: -1.5px;
    border-radius: 2px;
    background: var(--track);
  }
  .fill {
    position: absolute;
    right: 0;
    left: 0;
    border-radius: 2px;
    background: var(--ink);
  }
  .thumb {
    position: absolute;
    left: 50%;
    width: 14px;
    height: 14px;
    margin: -7px 0 0 -7px;
    border-radius: 50%;
    background: var(--ink);
    box-shadow: 0 0 0 4px var(--bg);
    transition: scale 0.1s;
  }
  .slider:hover .thumb {
    scale: 1.15;
  }
  .slider.held .thumb {
    scale: 0.85;
  }
  .off .thumb {
    scale: 1;
    background: var(--disabled);
  }
  .off .fill {
    background: none;
  }
  :global(html[data-keys]:not([data-guide-shows])) .slider:focus-visible .thumb {
    outline: 2px solid var(--ink);
    outline-offset: 2px;
  }
  @media (forced-colors: active) {
    .track,
    .fill,
    .thumb {
      forced-color-adjust: none;
    }
  }
</style>
