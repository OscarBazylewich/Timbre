<!-- A filter's frequency or Q as a knob: three quarters of a circle, the same per cent at each step. Drag it up or
     down; ↑ ↓ one step, Page Up and Down 20, the mouse wheel once
     it has the focus. -->
<script lang="ts">
  import { tip } from "../../../lib/ui/tooltip";
  import { KNOB_STEPS, knobNumber, knobStep, notches, numberText, WHEEL_STEPS, within, type Limit } from "./values";

  interface Props {
    /** its filter's number */
    n: number;
    what: "frequency" | "Q";
    value: number;
    limit: Limit;
    disabled: boolean;
    guide: string;
    onturn: (value: number) => void;
  }
  let { n, what, value, limit, disabled, guide, onturn }: Props = $props();

  /** The whole turn in 300 px. */
  const STEPS_PER_PX = 2;

  let el: HTMLDivElement;
  /** Its own step: a value it shows already leaves it there (through three digits it could land one beside). */
  let own = 0;
  const step = $derived.by(() => {
    if (knobNumber(own, limit) !== value) own = knobStep(value, limit);
    return own;
  });
  const angle = $derived(((225 - (270 * step) / KNOB_STEPS) * Math.PI) / 180);

  function turnTo(next: number): void {
    if (disabled) return;
    own = within(Math.round(next), { min: 0, max: KNOB_STEPS });
    const v = knobNumber(own, limit);
    if (v !== value) onturn(v);
  }

  let from = $state<{ y: number; step: number } | null>(null);
  function press(e: PointerEvent): void {
    if (e.button !== 0 || disabled) return;
    el.focus({ preventScroll: true });
    el.setPointerCapture?.(e.pointerId);
    from = { y: e.clientY, step };
  }
  function move(e: PointerEvent): void {
    if (!from) return;
    if (!e.buttons) from = null;
    else turnTo(from.step + (from.y - e.clientY) * STEPS_PER_PX);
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
    if (steps) turnTo(step + steps);
  }

  const KEYS: Record<string, number> = {
    ArrowUp: 1,
    ArrowRight: 1,
    ArrowDown: -1,
    ArrowLeft: -1,
    PageUp: 20,
    PageDown: -20,
    Home: -Infinity,
    End: Infinity,
  };
  function key(e: KeyboardEvent): void {
    if (!(e.key in KEYS) || e.ctrlKey || e.altKey || e.metaKey) return;
    e.preventDefault();
    turnTo(step + KEYS[e.key]);
  }
</script>

<div
  bind:this={el}
  class={["knob", from && "held", disabled && "off"]}
  role="slider"
  tabindex={disabled ? -1 : 0}
  aria-label={`Filter ${n} ${what} knob`}
  aria-orientation="vertical"
  aria-valuemin={limit.min}
  aria-valuemax={limit.max}
  aria-valuenow={value}
  aria-valuetext={`${numberText(value)}${limit.unit ? ` ${limit.unit}` : ""}`}
  aria-disabled={disabled || undefined}
  use:tip={`Filter ${n} ${what} · drag up or down · arrow keys: 1 step`}
  data-own-focus
  data-guide={`${guide}:${n}`}
  data-help="#sliders"
  onpointerdown={press}
  onpointermove={move}
  onpointerup={() => (from = null)}
  onlostpointercapture={() => (from = null)}
  onwheel={wheel}
  onkeydown={key}
>
  <svg viewBox="0 0 38 38" aria-hidden="true">
    <path class="ring" d="M8.4 29.6A15 15 0 1 1 29.6 29.6" />
    <g transform={`translate(${19 + 15 * Math.cos(angle)} ${19 - 15 * Math.sin(angle)})`}>
      <circle class="focus" r="6" />
      <circle class="mark" r="3" />
    </g>
  </svg>
</div>

<style>
  .knob {
    width: 38px;
    height: 38px;
    outline: none;
    touch-action: none;
    user-select: none;
  }
  svg {
    display: block;
    overflow: visible;
  }
  .ring {
    fill: none;
    stroke: var(--track);
    stroke-width: 2.5;
    stroke-linecap: round;
  }
  .mark {
    fill: var(--ink);
    transition: r 0.1s;
  }
  .focus {
    fill: none;
    stroke: none;
    stroke-width: 1.5;
  }
  .knob:hover .mark {
    r: 4px;
  }
  .knob.held .mark {
    r: 2.5px;
  }
  .off .mark {
    r: 3px;
    fill: var(--disabled);
  }
  :global(html[data-keys]:not([data-guide-shows])) .knob:focus-visible .focus {
    stroke: var(--ink);
  }
</style>
