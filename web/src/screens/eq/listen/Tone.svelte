<!-- The tone: its slider, the frequency it plays, and the range the slider covers. Rust checks From and To (form
     "tone"): a wrong value turns its box red, its problem the tooltip, and isn't used; one past a limit moves to the
     limit as you leave the box, said. -->
<script lang="ts">
  import { call } from "../../../lib/api";
  import type { FormArgs } from "../../../lib/api/types/FormArgs.gen";
  import { turns } from "../../../lib/forms/turns";
  import { NumberBox } from "../../../lib/ui";
  import { words, type MakeEq } from "../layout/eq.svelte";
  import Slide from "./Slide.svelte";
  import { PLACES, toneText, type Sound } from "./sound.svelte";

  let { eq, sound }: { eq: MakeEq; sound: Sound } = $props();

  type End = "from" | "to";
  /** What you typed (null: the value in use shows), and what is wrong with it. */
  const own = $state<Record<End, string | null>>({ from: null, to: null });
  const bad = $state<Record<End, string>>({ from: "", to: "" });
  const inTurn = turns((e) => eq.say(words(e)));

  const ask = (end: End, text: string): FormArgs => ({
    form: "tone",
    path: `tone.${end}`,
    kind: "num",
    text,
    settings: { tone: { from: sound.from, to: sound.to } },
  });
  const use = (end: End, value: unknown) => sound.setRange({ [end]: Math.trunc(value as number) });

  async function check(end: End): Promise<boolean> {
    const text = own[end] ?? String(sound[end]);
    const answer = await call("form_typed", ask(end, text));
    if ((own[end] ?? String(sound[end])) !== text) return false; // (typed on: its own answer comes)
    bad[end] = answer.do === "bad" ? answer.words : "";
    if (answer.do !== "use") return false;
    if (answer.value !== sound[end]) use(end, answer.value);
    return true;
  }

  /** (a From above To is a problem of both: the other box is checked again) */
  function typed(end: End): void {
    void inTurn(async () => {
      if (await check(end)) await check(end === "from" ? "to" : "from");
    });
  }

  function leave(end: End): void {
    void inTurn(async () => {
      const text = own[end];
      if (text === null) return;
      const answer = await call("form_left", ask(end, text));
      if (own[end] !== text) return;
      if (typeof answer.value === "number") use(end, answer.value);
      if (answer.say) eq.say(answer.say);
      if (answer.show === null && typeof answer.value !== "number" && bad[end]) return; // (it stays, red)
      own[end] = null;
      bad[end] = "";
      await check(end === "from" ? "to" : "from");
    });
  }
</script>

{#snippet box(end: End, name: string)}
  <NumberBox
    bind:value={() => own[end] ?? String(sound[end]), (text) => (own[end] = text)}
    {name}
    bad={bad[end]}
    width={70}
    data-guide={`listen-tone-${end}`}
    data-help="#tone-from"
    oninput={() => typed(end)}
    onblur={() => leave(end)}
    onkeydown={(e) => {
      if (e.key === "Enter") leave(end);
    }}
  />
{/snippet}

<div class="tone">
  <span>Tone</span>
  <Slide
    name="Tone frequency"
    min={0}
    max={PLACES}
    value={Math.round(sound.place * PLACES)}
    text={toneText(sound.hz)}
    onslide={(at) => sound.setPlace(at / PLACES)}
    onkeep={() => sound.save({ tone: sound.place })}
    data-guide="listen-tone"
  />
  <span class="hz">{toneText(sound.hz)}</span>
  <span class="range">from {@render box("from", "Tone from")} to {@render box("to", "Tone to")} Hz</span>
</div>

<style>
  .tone {
    display: flex;
    align-items: center;
    gap: 12px;
  }
  .tone > :global(.slider) {
    flex: 1 1 120px;
    min-width: 80px;
  }
  .hz {
    flex: none;
    width: 72px;
    font-variant-numeric: tabular-nums;
  }
  .range {
    display: inline-flex;
    flex: none;
    align-items: center;
    gap: 8px;
  }
</style>
