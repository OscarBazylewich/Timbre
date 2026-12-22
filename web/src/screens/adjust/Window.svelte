<!-- Adjust the target (EQ-ADJ; demo J): the target's tilt, bass, half-tilt, ear gain, treble and air, each value at
     once in Make an EQ's graph beside it. A part's Hz and Q are gray while its value is 0: they change nothing then.
     Make an EQ keeps and saves the values (talk.ts). -->
<script lang="ts">
  import { onMount, untrack } from "svelte";
  import { call } from "../../lib/api";
  import { studioError } from "../../lib/api/errors";
  import { guideName } from "../../lib/api/conventions";
  import type { EqState } from "../../lib/api/types/EqState.gen";
  import { TextField, type BoxRules } from "../../lib/forms";
  import { helpOf } from "../../lib/help";
  import { anyPopupOpen, askText, Button, InfoMark, MessageLine, NumberBox, Select, tip } from "../../lib/ui";
  import { allowed, numberText } from "../eq/method/words";
  import MessageBox from "../main/MessageBox.svelte";
  import { ask, onNews, type Values } from "./talk";

  const PARTS: readonly { name: string; value: string; unit: string; hz?: string; q?: string }[] = [
    { name: "Tilt", value: "tilt", unit: "dB/oct" },
    { name: "Bass", value: "bass_gain", unit: "dB", hz: "bass_freq", q: "bass_q" },
    { name: "Half-tilt", value: "halftilt_gain", unit: "dB", hz: "halftilt_freq" },
    { name: "Ear gain", value: "ear_gain", unit: "dB", hz: "ear_freq", q: "ear_q" },
    { name: "Treble", value: "treble_gain", unit: "dB", hz: "treble_freq", q: "treble_q" },
    { name: "Air", value: "air_gain", unit: "dB", hz: "air_freq", q: "air_q" },
  ];
  const ABOUT = "Use ↑/↓ or the scroll wheel in the Value and Q fields. Hz and Q apply only when value isn't 0.";
  const HZ = "Shelf start frequency, or center frequency for half-tilt and ear gain";
  const Q = "Shelf slope, or ear gain width";
  const SAVE = "Save as a target";

  /** `shown`: a demo of the Guide shows the window with this state and these values, in the page: it is only looked at
   * then. It asks and hears nothing. */
  let { shown }: { shown?: { app: EqState; values: Values } } = $props();

  let app = $state.raw<EqState | null>(untrack(() => shown?.app) ?? null);
  let values = $state.raw<Values>(untrack(() => shown?.values) ?? {});
  let line = $state<MessageLine>();
  /** Why the window has no values, or why the target wasn't saved. */
  let error = $state<{ title: string; words: string } | null>(null);

  const adjusted = $derived(PARTS.some((p) => values[p.value]));
  const path = (key: string) => `target_adjust.${key}`;
  const say = (words: string, ms?: number, undo?: () => void) => line?.say(words, ms, undo);
  const why = (e: unknown) => studioError(e, "").words;
  const stem = (name: string) => name.replace(/(?<=.)\.[^.]*$/, "");
  const tooltip = (key: string) => [helpOf(path(key)).line, allowed(app!.limits, path(key))].filter(Boolean).join("\n");

  function set(next: Values): void {
    values = next;
    ask({ do: "set", values: next });
  }
  const change = (at: string, value: unknown) => {
    const key = at.replace("target_adjust.", "");
    if (values[key] !== value) set({ ...values, [key]: value as number });
  };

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

  let clears = $state(0);
  function clear(): void {
    const before = values;
    clears++;
    set({ ...(app!.defaults.target_adjust as Values) });
    say("Target adjustments reset to 0.", undefined, () => set(before));
  }

  async function save(): Promise<void> {
    try {
      const { inputs } = await call("eq_state");
      const text = `${stem(inputs.active_target) || "Target"} (adjusted)`;
      const name = (await askText({ title: SAVE, label: "Name of your target", text, verb: "Save" }))?.trim();
      if (name) ask({ do: "save", name });
    } catch (e) {
      error = { title: SAVE, words: why(e) };
    }
  }

  const close = () => void call("win_close", {}).catch(() => {});
  function keydown(e: KeyboardEvent): void {
    if (shown || e.key !== "Escape" || e.defaultPrevented || anyPopupOpen()) return;
    e.preventDefault();
    close();
  }

  onMount(() => {
    if (shown) return;
    const off = onNews((news) => {
      if (news.values) values = news.values;
      if (news.error) error = { title: SAVE, words: news.error };
      if (news.saved) say(`Saved “${stem(news.saved)}” as your active target`, undefined, () => ask({ do: "undo" }));
    });
    call("eq_state").then(
      (state) => {
        app = state;
        values = state.settings.target_adjust as Values;
      },
      (e: unknown) => (error = { title: "Adjust the target", words: why(e) }),
    );
    return off;
  });
</script>

<svelte:window onkeydown={keydown} />

<main class="adjust">
  {#if app}
    <div class="grid">
      <span class="head value"
        >Value<InfoMark words={ABOUT} name="the values" data-guide="adjust-about" /></span
      >
      <span class="head hz" use:tip={HZ}>Hz</span>
      <span class="head q" use:tip={Q}>Q</span>
      {#each PARTS as { name, value, unit, hz, q } (value)}
        {@const off = !values[value]}
        <span class="name" use:tip={tooltip(value)}>{name}</span>
        <TextField
          path={path(value)}
          kind="num"
          name={`${name} value (${unit})`}
          text={numberText(values[value])}
          width={76}
          tooltip={tooltip(value)}
          arrows
          back={clears}
          {rules}
          onchange={change}
          {say}
        />
        <span class="unit">{unit}</span>
        {#if !hz}
          <span class="unit full">full range</span>
        {:else if off}
          <NumberBox
            value={numberText(values[hz])}
            name={`${name} frequency (Hz)`}
            width={70}
            disabled
            data-guide={guideName("box", path(hz))}
            data-help={path(hz)}
          />
        {:else}
          <TextField
            path={path(hz)}
            kind="num"
            name={`${name} frequency (Hz)`}
            text={numberText(values[hz])}
            width={70}
            tooltip={tooltip(hz)}
            back={clears}
            {rules}
            onchange={change}
            {say}
          />
        {/if}
        {#if q}
          <Select
            items={(app.choices[path(q)] ?? []).map((v) => ({ value: v as number, text: numberText(v) }))}
            value={values[q]}
            name={`${name} Q`}
            width={76}
            disabled={off}
            tooltip={tooltip(q)}
            onchoose={(v) => change(path(q), v)}
            data-guide={guideName("box", path(q))}
            data-help={path(q)}
          />
        {/if}
      {/each}
    </div>
    <div class="said"><MessageLine bind:this={line} /></div>
    <div class="win-foot">
      <Button disabled={!adjusted} data-guide="adjust-clear" onclick={clear}>Clear adjustments</Button>
      <span class="grow"></span>
      <Button
        disabled={!adjusted}
        tooltip="Save and select as a new target, resetting adjustments to 0"
        data-guide="adjust-save"
        data-help="#target-save"
        onclick={() => void save()}>{SAVE}</Button
      >
    </div>
  {/if}
</main>
{#if error}
  <MessageBox {...error} onok={() => (error = null)} />
{/if}

<style>
  .adjust {
    display: flex;
    flex-direction: column;
    height: 100%;
    overflow: auto;
  }
  .grid {
    display: grid;
    grid-template-columns: minmax(72px, 1fr) 76px 44px 70px 76px;
    gap: 8px 10px;
    align-items: center;
    padding: 8px 18px 0;
  }
  .head {
    display: flex;
    align-items: center;
    height: 24px;
    color: var(--ink2);
    font-size: 12px;
  }
  .head.value {
    grid-column: 2 / 4;
  }
  .head > :global(.info-mark) {
    width: 24px;
    height: 24px;
  }
  .name {
    grid-column: 1;
  }
  .unit {
    color: var(--ink2);
    font-size: 12px;
    white-space: nowrap;
  }
  .full {
    grid-column: 4 / 6;
  }
  .said {
    flex: 1;
    display: flex;
    flex-direction: column;
    justify-content: center;
    min-height: 32px;
    padding: 0 10px 0 18px;
  }
  .grow {
    flex: 1;
  }
</style>
