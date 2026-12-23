<!-- The handles on the EQ graph: a numbered dot for each filter of the EQ shown, at its frequency on its own curve (a
     shelf's half way up). Drag: frequency and gain; the mouse wheel: Q; right-click: its type, Remove; a double-click
     beside them: a new filter. A press on one brings its filter's column into sight. The filters editor's controls do
     the same with the keyboard. -->
<script lang="ts">
  import { onDestroy, untrack } from "svelte";
  import type { EqFilter } from "../../../lib/api/types/EqFilter.gen";
  import { across, hzAt } from "../../../lib/graph/scales";
  import { Menu, type MenuItem } from "../../../lib/ui";
  import { tip } from "../../../lib/ui/tooltip";
  import type { HandlesProps } from "../layout/slots";
  import { editingOf } from "./editing.svelte";
  import { freqOf, gainOf, handleTip, KINDS, NEW_FILTER, notches, placeNumbers, qAfter, typeOf, within } from "./values";

  let { eq, range, plot }: HandlesProps = $props();
  const editing = untrack(() => editingOf(eq));

  /** The graphs' scales fit the EQ again this long after the mouse wheel stops (ms). */
  const SETTLE_MS = 400;
  /** A press that moves less is a click (px). */
  const STILL = 3;

  $effect.pre(() => {
    void eq.shown;
    untrack(() => editing.follow());
  });

  const filters = $derived(eq.shows("handles") ? editing.seen : []);
  let width = $state(0);
  let height = $state(0);
  function measured(el: HTMLElement): (() => void) | void {
    const measure = () => ([width, height] = [el.clientWidth, el.clientHeight]);
    untrack(measure);
    if (typeof ResizeObserver === "undefined") return;
    const watch = new ResizeObserver(measure);
    watch.observe(el);
    return () => watch.disconnect();
  }

  /** How high a handle stands (dB). */
  const heightOf = (f: EqFilter) => (typeOf(f) === "PK" ? f.gain : f.gain / 2);
  const part = (v: number) => within(v, { min: 0, max: 1 });
  const places = $derived(
    filters.map((f) => ({
      x: part(across(Math.max(f.freq, 1))) * width,
      y: part((range[1] - heightOf(f)) / (range[1] - range[0])) * height,
    })),
  );
  const numbers = $derived(placeNumbers(places, width, height));

  /** The frequency and dB at a place on the plot (px in the window). */
  function valuesAt(x: number, y: number): { hz: number; db: number } {
    const box = plot!.getBoundingClientRect();
    const [left, top] = [box.left + plot!.clientLeft, box.top + plot!.clientTop];
    return {
      hz: hzAt((x - left) / plot!.clientWidth),
      db: range[1] - ((y - top) / plot!.clientHeight) * (range[1] - range[0]),
    };
  }

  // ---------------------------------------------------------------- a drag

  interface Drag {
    i: number;
    id: string;
    made: number;
    /** where it was pressed, and how far from the handle's middle */
    x: number;
    y: number;
    dx: number;
    dy: number;
    moved: boolean;
  }
  let drag = $state.raw<Drag | null>(null);

  function press(i: number, e: PointerEvent & { currentTarget: HTMLElement }): void {
    if (e.button !== 0 || !eq.shown) return;
    const box = e.currentTarget.getBoundingClientRect();
    const [dx, dy] = [e.clientX - (box.left + box.width / 2), e.clientY - (box.top + box.height / 2)];
    drag = { i, id: eq.shown.id, made: editing.made, x: e.clientX, y: e.clientY, dx, dy, moved: false };
    e.currentTarget.setPointerCapture?.(e.pointerId);
    editing.reveal(i);
  }

  function move(e: PointerEvent): void {
    if (!drag) return;
    // (its let-go was missed, or another EQ is shown)
    if (!e.buttons || drag.id !== eq.shown?.id || drag.made !== editing.made) return letGo();
    if (!drag.moved) {
      if (Math.hypot(e.clientX - drag.x, e.clientY - drag.y) < STILL) return;
      drag = { ...drag, moved: true };
      eq.hold();
    }
    const { hz, db } = valuesAt(e.clientX - drag.dx, e.clientY - drag.dy);
    const gain = typeOf(editing.filters[drag.i]) === "PK" ? db : db * 2;
    editing.change(drag.i, { freq: freqOf(hz, editing.limit("freq")), gain: gainOf(gain, editing.limit("gain")) });
  }

  function letGo(): void {
    const was = drag;
    drag = null;
    if (was?.moved) settle();
  }

  function settle(): void {
    clearTimeout(settling);
    settling = undefined;
    if (drag?.moved) return;
    eq.letGo();
    editing.fit();
  }

  let settling: ReturnType<typeof setTimeout> | undefined;
  function wheel(i: number, e: WheelEvent): void {
    const by = notches(e);
    if (!by || e.ctrlKey) return;
    e.preventDefault();
    editing.change(i, { q: qAfter(editing.filters[i].q, by, editing.limit("q")) });
    eq.hold();
    clearTimeout(settling);
    settling = setTimeout(settle, SETTLE_MS);
  }

  onDestroy(() => {
    drag = null;
    settle();
  });

  // ---------------------------------------------------------------- the menu, and a new filter

  let menu = $state.raw<{ i: number; made: number; x: number; y: number } | null>(null);
  const items = $derived.by((): MenuItem[] => {
    const open = menu;
    const f = open && filters[open.i];
    if (!f) return [];
    return [
      ...Object.entries(KINDS).map(([type, text]) => ({
        text,
        checked: typeOf(f) === type,
        onclick: () => editing.change(open.i, { type }),
      })),
      { kind: "separator" as const },
      { text: "Remove", onclick: () => editing.remove(open.i) },
    ];
  });

  $effect(() => {
    const el = plot;
    if (!el) return;
    const add = (e: MouseEvent) => {
      if (e.target instanceof Element && e.target.closest("[data-handle], .menu")) return;
      // (a hidden feature does nothing by accident)
      if (!eq.shows("manual") && !(eq.shown && eq.shows("handles"))) return;
      const { hz, db } = valuesAt(e.clientX, e.clientY);
      editing.addFromGraph({
        ...NEW_FILTER,
        freq: freqOf(hz, editing.limit("freq")),
        gain: gainOf(db, editing.limit("gain")),
      });
    };
    el.addEventListener("dblclick", add);
    return () => el.removeEventListener("dblclick", add);
  });
</script>

<div class="handles" aria-hidden="true" {@attach measured}>
  {#each filters as f, i (i)}
    <!-- svelte-ignore a11y_no_static_element_interactions (the editor's controls are the keyboard's way) -->
    <div
      class={["handle", !f.enabled && "off", drag?.i === i && "held"]}
      data-handle={i + 1}
      style:transform={`translate(${places[i].x}px, ${places[i].y}px)`}
      use:tip={handleTip(f, i)}
      onpointerdown={(e) => press(i, e)}
      onpointermove={move}
      onpointerup={letGo}
      onpointercancel={letGo}
      onlostpointercapture={letGo}
      onwheel={(e) => wheel(i, e)}
      oncontextmenu={(e) => {
        e.preventDefault();
        if (drag?.moved) return;
        menu = { i, made: editing.made, x: e.clientX, y: e.clientY };
        editing.reveal(i);
      }}
    >
      <span class="number" style:transform={`translate(-50%, -50%) translate(${numbers[i].x}px, ${numbers[i].y}px)`}>
        {i + 1}
      </span>
    </div>
  {/each}
</div>
{#if menu && menu.made === editing.made && items.length}
  {#key menu}
    <Menu {items} anchor={menu} name={`Filter ${menu.i + 1}`} onclose={() => (menu = null)} />
  {/key}
{/if}

<style>
  .handles {
    position: absolute;
    inset: 0;
    pointer-events: none;
  }
  /* (its dot is smaller than what the pointer finds) */
  .handle {
    position: absolute;
    top: -9px;
    left: -9px;
    width: 18px;
    height: 18px;
    border-radius: 50%;
    pointer-events: auto;
    touch-action: none;
    user-select: none;
  }
  .handle::before {
    content: "";
    position: absolute;
    inset: 3.5px;
    border-radius: 50%;
    background: var(--g-eq);
    box-shadow: 0 0 0 3px var(--bg);
  }
  .handle.off::before {
    border: 2px solid var(--muted);
    background: var(--bg);
  }
  .handle:hover,
  .handle.held {
    z-index: 1;
  }
  .handle:hover::before,
  .handle.held::before {
    border: 0;
    background: var(--g-eq);
    box-shadow: 0 0 0 2px var(--muted);
  }
  .number {
    position: absolute;
    top: 50%;
    left: 50%;
    color: var(--ink2);
    font-size: 11px;
    line-height: 12px;
    /* (readable where the curve runs through it) */
    text-shadow:
      0 0 2px var(--bg),
      0 0 2px var(--bg),
      0 0 3px var(--bg);
    pointer-events: none;
  }
  @media (forced-colors: active) {
    .handle::before {
      forced-color-adjust: none;
    }
  }
</style>
