<!-- 2 Trace: the app's own trace, the curves, the tools to trace by hand, and how a line is followed. -->
<script lang="ts">
  import { helpOf } from "../../../lib/help";
  import Button from "../../../lib/ui/Button.svelte";
  import Check from "../../../lib/ui/Check.svelte";
  import Icon from "../../../lib/ui/Icon.svelte";
  import Segmented from "../../../lib/ui/Segmented.svelte";
  import { tip } from "../../../lib/ui/tooltip";
  import { strokeOf } from "../draw";
  import type { Tracer } from "../tracer.svelte";
  import Tag from "./Tag.svelte";
  import TypedBox from "./TypedBox.svelte";
  import { set } from "./values";

  let { tracer }: { tracer: Tracer } = $props();
  const s = $derived(tracer.state);

  const TOOLS = [
    { value: "trace", text: "Click curve" },
    { value: "draw", text: "Draw" },
    { value: "erase", text: "Erase" },
    { value: "pan", text: "Move", tip: "Pan image: drag, Space+drag, or right-drag (H)" },
  ] as const;

  const colour = $derived(s?.curves[s.cur]?.colour);
  const edit = (action: "smooth" | "undo" | "redo" | "clear") => tracer.go("trace_edit", { action });

  let rows = $state<HTMLElement>();
  let count = 0;
  // A curve came or went, so a row can now be another curve's: the name box you typed in gives the focus to the picture
  // (1.7.17 made the rows anew), and the next letters rename no other curve. Before the page changes: a removed row's
  // box would take the focus with it.
  $effect.pre(() => {
    const now = s?.curves.length ?? 0;
    if (now !== count && rows?.contains(document.activeElement)) tracer.stage?.focus({ preventScroll: true });
    count = now;
  });

  // (the handle follows the pointer at once, not only at Rust's answer: until the last move's answer, as a move joined
  // to one that waits is answered before it)
  let dragged = $state<number | null>(null);
  let moves = 0;
  const tolerance = $derived(dragged ?? s?.values.tol ?? 8);
  async function drag(tol: number) {
    dragged = tol;
    moves++;
    await set(tracer, "tol", tol);
    if (!--moves) dragged = null;
  }
</script>

{#if s}
  <div class="row gap">
    <Button
      kind="accent"
      icon="run"
      tooltip="Auto-detect and trace a curve; click again for the next one (A)"
      disabled={!tracer.hasPicture}
      data-guide="trace-auto"
      onclick={() => tracer.go("trace_auto", {})}>Trace automatically</Button
    >
    {#if colour}
      <span class="row" data-guide="trace-colour" use:tip={"Curve color to trace"}>
        <span class="ink2">Traced color</span>
        <span class="swatch" style:background={`rgb(${colour.join(" ")})`}></span>
      </span>
    {/if}
  </div>

  <h2 class="w-head">Curves</h2>
  <div class="curves" data-guide="trace-curves" bind:this={rows}>
    {#each s.curves as curve, i (i)}
      {@const name = curve.name || String(i + 1)}
      <div class={["c-row", i === s.cur && "selected"]} aria-current={i === s.cur || undefined}>
        <button
          type="button"
          class="pick"
          aria-label={`Select curve ${name}`}
          data-guide={`trace-pick:${i}`}
          use:tip={"Select this curve for tracing"}
          onclick={() => tracer.go("trace_curve", { action: "select", index: i })}
          ><span class="dot" style:background={strokeOf(i)}></span></button
        >
        <TypedBox
          value={curve.name}
          rev={s.rev}
          follows
          typed={(text) =>
            tracer.go(
              "trace_curve",
              { action: "rename", index: i, name: text },
              { join: (before) => (before.action === "rename" && before.index === i ? { ...before, name: text } : null) },
            )}
          name={`Curve ${i + 1}'s name`}
          tooltip="Curve name (used in filenames, e.g. L, R)"
          maxlength={12}
          data-guide={`trace-name:${i}`}
          onfocus={() => {
            if (i !== s.cur) void tracer.go("trace_curve", { action: "select", index: i, typing: true });
          }}
        />
        <span class="px muted small">{curve.count}</span>
        <button
          type="button"
          class="btn icon-only x"
          aria-label={`Remove curve ${name}`}
          data-guide={`trace-remove-curve:${i}`}
          use:tip={"Remove curve"}
          onclick={() => tracer.go("trace_curve", { action: "remove", index: i })}><Icon name="close" /></button
        >
      </div>
    {/each}
  </div>
  <div class="add">
    <Button
      icon="add"
      disabled={!tracer.hasPicture}
      data-guide="trace-add-curve"
      onclick={() => tracer.go("trace_curve", { action: "add" })}>Add a curve</Button
    >
    {#if s.curves_note}<span class="muted small" data-guide="trace-curves-note">{s.curves_note}</span>{/if}
  </div>

  <h2 class="w-head">Trace manually</h2>
  <Segmented
    small
    wide
    name="Trace manually"
    items={[...TOOLS]}
    value={s.tool}
    onchoose={(tool) => tracer.go("trace_tool", { tool })}
    data-guide="trace-tools"
  />
  <div class="row edits">
    <Button tooltip="Smooth the selected curve (S)" disabled={!s.traced} data-guide="trace-smooth" onclick={() => edit("smooth")}
      >Smooth</Button
    >
    <Button icon="undo" tooltip="Undo (Ctrl+Z)" disabled={!s.undo} data-guide="trace-undo" onclick={() => edit("undo")} />
    <Button icon="redo" tooltip="Redo (Ctrl+Shift+Z)" disabled={!s.redo} data-guide="trace-redo" onclick={() => edit("redo")} />
    <span class="grow"></span>
    <Button
      tooltip="Clear the selected curve (Delete)"
      disabled={!s.traced}
      data-guide="trace-clear"
      onclick={() => edit("clear")}>Clear</Button
    >
  </div>

  <h2 class="w-head">Line settings</h2>
  <p class="muted small">For Trace automatically and Click curve</p>
  <div class="setting">
    <span class="ink2">Color tolerance</span>
    <input
      type="range"
      class="slider grow"
      min="8"
      max="128"
      aria-label="Color tolerance"
      value={tolerance}
      style:--v={`${((tolerance - 8) / 120) * 100}%`}
      data-guide="trace-tol"
      data-help="#tr-tol"
      use:tip={helpOf("#tr-tol").line}
      oninput={(e) => drag(e.currentTarget.valueAsNumber)}
    />
    <Tag {tracer} of="tol" />
  </div>
  <div class="setting">
    <Check
      bind:checked={() => s.values.dashed, (on) => set(tracer, "dashed", on)}
      text="Dashed or dotted line"
      data-guide="trace-dashed"
      data-help="#tr-dashed"
    />
    <Tag {tracer} of="dashed" />
  </div>
{/if}

<style>
  .w-head {
    margin: 16px 0 6px;
  }
  .swatch {
    width: 18px;
    height: 18px;
    border-radius: 5px;
    box-shadow: inset 0 0 0 1px var(--line);
  }
  .curves {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .c-row {
    display: flex;
    align-items: center;
    gap: 4px;
    padding: 3px 6px;
    border-radius: 8px;
  }
  .c-row.selected {
    background: var(--tint);
  }
  .c-row :global(.textbox) {
    flex: 1;
    width: 0;
  }
  .pick {
    display: grid;
    flex: none;
    place-items: center;
    width: 24px;
    height: 24px;
    padding: 0;
    border: 0;
    border-radius: 6px;
    background: none;
  }
  .pick:hover {
    background: var(--field-hover);
  }
  .dot {
    width: 9px;
    height: 9px;
    border-radius: 50%;
  }
  .px {
    flex: none;
    min-width: 58px;
    text-align: right;
  }
  .c-row .x {
    width: 28px;
    height: 28px;
  }
  .x > :global(svg.i) {
    width: 11px;
    height: 11px;
  }
  .add {
    display: flex;
    align-items: center;
    gap: 12px;
    margin-top: 8px;
  }
  .edits {
    margin-top: 10px;
  }
  .setting {
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: var(--ctl-h);
  }
  @media (forced-colors: active) {
    .dot,
    .swatch {
      forced-color-adjust: none;
    }
    .c-row.selected {
      forced-color-adjust: none;
      background: Highlight;
      color: HighlightText;
    }
    .selected > .px {
      color: inherit;
    }
    .c-row.selected > .x {
      border-color: HighlightText;
      color: HighlightText;
    }
  }
</style>
