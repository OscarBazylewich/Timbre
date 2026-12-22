<!-- The panel's tab Choose: Target and Measurement with the lines under them, Rig change, and EQ method (W6). -->
<script lang="ts">
  import { Button, Check, tip } from "../../../lib/ui";
  import type { MakeEq } from "./eq.svelte";
  import FileRow from "./FileRow.svelte";
  import { deviceItems, measuredWords, targetItems } from "./files";
  import { adjustedWords } from "./settings";
  import Slot from "./Slot.svelte";
  import type { Parts } from "./slots";

  let { eq, parts }: { eq: MakeEq; parts: Parts | null } = $props();

  const adjusted = $derived(adjustedWords(eq.settings));
  const measured = $derived(measuredWords(eq.inputs, eq.devices));
</script>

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
        onclick={() => void eq.open("adjust")}
      />
    {/if}
  </FileRow>
  {#if adjusted}<p class="line" data-guide="target-adjusted">{adjusted}</p>{/if}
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

<style>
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
