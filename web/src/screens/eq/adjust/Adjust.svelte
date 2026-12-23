<!-- Adjust, under the Target row (EQ-ADJ): the target's tilt, bass, half-tilt, ear gain, treble and air, each value at
     once on the graph beside it. A part's Hz and Q are gray while its value is 0: they change nothing then. -->
<script lang="ts">
  import { call } from "../../../lib/api";
  import { guideName } from "../../../lib/api/conventions";
  import { moveFocusOff } from "../../../lib/api/focus-ring";
  import { TextField, type BoxRules } from "../../../lib/forms";
  import { helpOf } from "../../../lib/help";
  import { askText, Button, InfoMark, NumberBox, Select, tip } from "../../../lib/ui";
  import type { MakeEq } from "../layout/eq.svelte";
  import { stem } from "../layout/files";
  import { allowed, numberText } from "../method/words";
  import { SAVE, saveTarget } from "./save";

  /** The target_adjust of the settings: "tilt", "bass_gain", "bass_freq" ... */
  type Values = Readonly<Record<string, number>>;

  const PARTS: readonly { name: string; value: string; unit: string; hz?: string; q?: string }[] = [
    { name: "Tilt", value: "tilt", unit: "dB/oct" },
    { name: "Bass", value: "bass_gain", unit: "dB", hz: "bass_freq", q: "bass_q" },
    { name: "Half-tilt", value: "halftilt_gain", unit: "dB", hz: "halftilt_freq" },
    { name: "Ear gain", value: "ear_gain", unit: "dB", hz: "ear_freq", q: "ear_q" },
    { name: "Treble", value: "treble_gain", unit: "dB", hz: "treble_freq", q: "treble_q" },
    { name: "Air", value: "air_gain", unit: "dB", hz: "air_freq", q: "air_q" },
  ];
  const ABOUT = "Use ↑/↓ in the dB and Q fields, or the scroll wheel in dB. Hz and Q apply only when dB isn't 0.";
  const HZ = "Shelf start frequency, or center frequency for half-tilt and ear gain";
  const Q = "Shelf slope, or ear gain width";
  /** px: the longest values whole (-19.5, 20000, 0.707), and the panel's narrowest with the longest name beside them. */
  const WIDTH = { value: 62, hz: 56, q: 70 };

  let { eq, id }: { eq: MakeEq; id: string } = $props();

  const values = $derived(eq.setting("target_adjust") as Values);
  const adjusted = $derived(PARTS.some((p) => values[p.value]));
  // (both buttons turn off with nothing left to clear: the focus leaves them first, to what Tab reaches next)
  let buttons = $state<HTMLElement>();
  $effect.pre(() => {
    if (!adjusted && buttons) moveFocusOff(buttons);
  });
  const path = (key: string) => `target_adjust.${key}`;
  const tooltip = (key: string) =>
    [helpOf(path(key)).line, allowed(eq.state.limits, path(key))].filter(Boolean).join("\n");

  function change(at: string, value: unknown): void {
    if (eq.setting(at) !== value) eq.set({ [at]: value });
  }

  const asks = (at: string, text: string) => ({
    form: "adjust" as const,
    path: at,
    text,
    settings: { target_adjust: { ...values } },
  });
  const rules: BoxRules = {
    typed: (at, kind, text) => call("form_typed", { ...asks(at, text), kind }),
    left: (at, kind, text) => call("form_left", { ...asks(at, text), kind }),
    step: (at, text, n) => call("form_step", { ...asks(at, text), n }),
  };
  let inputs = $state<Record<string, HTMLInputElement | undefined>>({});

  let clears = $state(0);
  function clear(): void {
    const before = values;
    clears++;
    eq.set({ target_adjust: eq.state.defaults.target_adjust });
    eq.say("Target adjustments reset to 0.", { undo: () => eq.set({ target_adjust: before }) });
  }

  async function save(): Promise<void> {
    const text = `${stem(eq.inputs.active_target) || "Target"} (adjusted)`;
    const name = (await askText({ title: SAVE, label: "Name of your target", text, verb: "Save" }))?.trim();
    if (name) await saveTarget(eq, name);
  }
</script>

{#snippet box(key: string, name: string, width: number, arrows = false)}
  <TextField
    bind:el={inputs[key]}
    path={path(key)}
    kind="num"
    {name}
    text={numberText(values[key])}
    {width}
    tooltip={tooltip(key)}
    {arrows}
    back={clears}
    {rules}
    onchange={change}
    say={(words) => eq.say(words, { anchor: inputs[key] })}
  />
{/snippet}

<div {id} class="adjust" role="group" aria-label="Target adjustments" data-guide="target-adjustments">
  <div class="grid">
    <span class="head value"
      >dB<InfoMark words={ABOUT} name="the values" data-guide="adjust-about" /></span
    >
    <span class="head" use:tip={HZ}>Hz</span>
    <span class="head" use:tip={Q}>Q</span>
    {#each PARTS as { name, value, unit, hz, q } (value)}
      {@const off = !values[value]}
      <span class="name" use:tip={tooltip(value)}>{name}</span>
      {@render box(value, `${name} value (${unit})`, WIDTH.value, true)}
      {#if !hz}
        <span class="unit">{unit}, full range</span>
      {:else if off}
        <NumberBox
          value={numberText(values[hz])}
          name={`${name} frequency (Hz)`}
          width={WIDTH.hz}
          disabled
          data-guide={guideName("box", path(hz))}
          data-help={path(hz)}
        />
      {:else}
        {@render box(hz, `${name} frequency (Hz)`, WIDTH.hz)}
      {/if}
      {#if q}
        <Select
          items={(eq.state.choices[path(q)] ?? []).map((v) => ({ value: v as number, text: numberText(v) }))}
          value={values[q]}
          name={`${name} Q`}
          width={WIDTH.q}
          disabled={off}
          tooltip={tooltip(q)}
          onchoose={(v) => change(path(q), v)}
          data-guide={guideName("box", path(q))}
          data-help={path(q)}
        />
      {/if}
    {/each}
  </div>
  <div class="buttons" bind:this={buttons}>
    <Button disabled={!adjusted} data-guide="adjust-clear" onclick={clear}>Clear adjustments</Button>
    <Button
      disabled={!adjusted}
      tooltip="Save and select as a new target, resetting adjustments to 0"
      data-guide="adjust-save"
      data-help="#target-save"
      onclick={() => void save()}>{SAVE}</Button
    >
  </div>
</div>

<style>
  .adjust {
    margin-top: 6px;
  }
  .grid {
    display: grid;
    grid-template-columns: minmax(0, 1fr) repeat(3, max-content);
    gap: 6px;
    align-items: center;
  }
  .head {
    display: flex;
    align-items: center;
    height: 24px;
    color: var(--ink2);
    font-size: 12px;
  }
  .head.value {
    grid-column: 2;
  }
  .head > :global(.info-mark) {
    width: 24px;
    height: 24px;
  }
  .name {
    grid-column: 1;
  }
  .unit {
    grid-column: 3 / 5;
    color: var(--ink2);
    font-size: 12px;
    white-space: nowrap;
  }
  .grid :global(:is(.number, .combo)) {
    padding-inline: 6px;
  }
  .grid :global(.number.with-steps) {
    padding-right: 20px;
  }
  .buttons {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    margin-top: 10px;
  }
</style>
