<!-- The panel's tab Choose: Target and Measurement with the lines under them, Rig change, and EQ method (W6), whose
     buttons stay in sight at the panel's bottom while the rest scrolls behind them. -->
<script lang="ts">
  import { onMount, untrack } from "svelte";
  import { fault } from "../../../lib/api/faults";
  import { Button, Check, tip } from "../../../lib/ui";
  import { notOpened } from "../../main/shell.svelte";
  import Adjust from "../adjust/Adjust.svelte";
  import { words, type MakeEq } from "./eq.svelte";
  import FileRow from "./FileRow.svelte";
  import { deviceItems, measuredWords, targetItems } from "./files";
  import { adjustedWords } from "./settings";
  import Slot from "./Slot.svelte";
  import type { Parts } from "./slots";

  let { eq, parts }: { eq: MakeEq; parts: Parts | null } = $props();

  const ADJUST_ID = "target-adjustments";
  /** Adjust is open: closed at the start, and as you left it when the page's web view comes back. */
  let mine = $state(untrack(() => eq.shell.kept("eq-adjust")) === true);
  const adjusting = $derived(eq.ready && eq.shows("adjust") && (eq.guided?.adjustOpen ?? mine));
  onMount(() => eq.shell.keep("eq-adjust", () => mine));

  const adjusted = $derived(adjustedWords(eq.settings));
  const measured = $derived(measuredWords(eq.inputs, eq.devices));
  let footEl = $state<HTMLElement>();
  let foot = $state(0);

  $effect(() => {
    if (!footEl || typeof ResizeObserver === "undefined") return;
    const el = footEl;
    const watch = new ResizeObserver(() => (foot = el.offsetHeight));
    watch.observe(el, { box: "border-box" });
    return () => watch.disconnect();
  });
</script>

<div class="above" style:--foot={`${foot}px`}>
  <div class="field">
    <span class="label">Target</span>
    <FileRow
      {eq}
      kind="target"
      items={targetItems(eq.inputs)}
      value={eq.target}
      onchoose={(name) => eq.chooseTarget(name)}
    >
      {#if eq.shows("adjust")}
        <Button
          icon="adjust"
          name="Adjust"
          tooltip="Adjust target tilt, bass, half-tilt, ear gain, treble, and air"
          data-guide="target-adjust"
          data-help="#target-adjust"
          pressed={adjusting}
          aria-pressed={undefined}
          aria-expanded={adjusting}
          aria-controls={adjusting ? ADJUST_ID : undefined}
          onclick={() => (mine = !mine)}
        />
      {/if}
    </FileRow>
    {#if adjusting}
      <Adjust {eq} id={ADJUST_ID} />
    {:else if adjusted}
      <p class="line" data-guide="target-adjusted">{adjusted}</p>
    {/if}
  </div>

  <div class="field">
    <span class="label">Measurement</span>
    <FileRow
      {eq}
      kind="measurement"
      items={deviceItems(eq.devices)}
      value={eq.device}
      onchoose={(name) => eq.chooseDevice(name)}
    />
    {#if measured}<p class="line" data-guide="measurement-files">{measured}</p>{/if}
    {#if eq.shows("other_meas")}
      <Button class="under" data-guide="other-measurements" onclick={() => void eq.open("others")}
        >Other measurements of this model</Button
      >
    {/if}
    {#if eq.previously}
      <div class="before" data-help="history.eqd_before">
        <p class="line" data-guide="eqd-before">{eq.previously}</p>
        <Button kind="quiet" data-guide="show-in-history" onclick={() => void eq.openHistory(true)}>Show in History</Button>
      </div>
    {/if}
  </div>

  <div class="field">
    <span class="label rig" use:tip={"Compensates for rig differences so the EQ corrects the device, not the rig"}
      >Rig change</span
    >
    <Check
      text="Change the target for the measurement's rig"
      checked={eq.setting("rig_convert.enabled") === true}
      onchange={(e) => eq.set({ "rig_convert.enabled": e.currentTarget.checked })}
      data-guide="rig-change"
      data-help="rig_convert.enabled"
    />
  </div>

  <section class="method" data-guide="eq-method">
    <h2>EQ method</h2>
    <Slot {eq} part={parts?.method} title="EQ method" />
  </section>
</div>
{#if eq.foot}
  <div class="foot" data-stays bind:this={footEl}>
    <svelte:boundary onerror={(e) => fault("Couldn't open EQ method", e)}>
      {@render eq.foot()}
      {#snippet failed(e)}<p class="failed" role="alert">{notOpened("EQ method", words(e), eq.shell.log)}</p>{/snippet}
    </svelte:boundary>
  </div>
{/if}

<style>
  /* (room for the focus frame of the last control) */
  .above {
    padding-bottom: 4px;
  }
  /* (a control that gets the focus comes into sight above the buttons and the fade) */
  .above :global(:is(button, input, textarea, select, summary, a, [tabindex]):not([popover] *)) {
    scroll-margin-bottom: calc(var(--foot) + 16px);
  }
  /* (it fills the panel's own padding, so nothing shows beside or under it) */
  .foot {
    position: sticky;
    z-index: 1;
    bottom: -18px;
    margin: 0 -18px -18px;
    padding: 8px 18px 18px;
    background: var(--bg);
    container-type: scroll-state;
  }
  /* (while there is more behind it: it fades out, over a line) */
  @container scroll-state(stuck: bottom) {
    .foot::before {
      content: "";
      position: absolute;
      right: 0;
      bottom: 100%;
      left: 0;
      height: 12px;
      border-bottom: 1px solid var(--line);
      background: linear-gradient(to top, var(--bg), transparent);
      pointer-events: none;
    }
  }
  .failed {
    white-space: pre-line;
    overflow-wrap: anywhere;
  }
  .field + .field {
    margin-top: 16px;
  }
  .label {
    display: block;
    width: fit-content;
    margin-bottom: 6px;
    color: var(--muted);
    font-size: 11.5px;
    font-weight: 500;
  }
  .label.rig {
    margin-bottom: 2px;
  }
  .field > :global(.check) {
    align-items: flex-start;
    font-size: 12px;
    line-height: 20px;
  }
  .line {
    margin-top: 6px;
    color: var(--ink2);
    font-size: 12px;
    line-height: 18px;
    overflow-wrap: anywhere;
  }
  .field > :global(.under) {
    margin-top: 8px;
    max-width: 100%;
  }
  .before {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 2px 8px;
    margin-top: 6px;
  }
  .before > .line {
    margin: 0;
  }
  /* (its words start where the line above them does) */
  .before > :global(.btn) {
    margin-left: -9px;
    padding: 0 9px;
  }
  @media (forced-colors: active) {
    .before > :global(.btn) {
      margin-left: 0;
    }
  }
  .method {
    margin-top: 22px;
    padding-top: 20px;
    border-top: 1px solid var(--line);
  }
  h2 {
    margin-bottom: 10px;
    font-size: 15px;
    font-weight: 600;
    line-height: 22px;
  }
</style>
