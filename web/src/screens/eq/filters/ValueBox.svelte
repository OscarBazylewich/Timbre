<!-- A box for a filter's gain, frequency or Q. Rust checks what you type (form "editor"): a wrong value turns the box
     red, its problem the tooltip, and isn't used. The box keeps your words while you type; Enter or leaving it shows
     the value in use, one past a limit moved to the limit and said. A slider, knob or handle that changes the value
     meanwhile shows its value in the box at once. -->
<script lang="ts">
  import { untrack } from "svelte";
  import { call } from "../../../lib/api";
  import type { FormArgs } from "../../../lib/api/types/FormArgs.gen";
  import { turns } from "../../../lib/forms/turns";
  import { NumberBox } from "../../../lib/ui";
  import { words } from "../layout/eq.svelte";
  import type { Editing } from "./editing.svelte";
  import { textOf, type Value } from "./values";

  interface Props {
    editing: Editing;
    /** the filter's place in the list */
    i: number;
    of: Value;
    value: number;
    disabled: boolean;
    name: string;
    tooltip: string;
    guide: string;
  }
  let { editing, i, of, value, disabled, name, tooltip, guide }: Props = $props();

  /** Your words; null: the value in use shows. */
  let own = $state<string | null>(null);
  let bad = $state("");
  /** The typing that your words belong to, and the value they gave last. It ends when the value changes from
   * elsewhere or the columns hold other filters: an answer to words from before is not used. */
  let typing: { made: number; given: number } | null = null;
  const inTurn = turns((e) => editing.eq.say(words(e)));
  const goesOn = (t: typeof typing) => t !== null && t === typing && t.made === editing.made && t.given === value;

  $effect(() => {
    void [editing.made, value];
    untrack(() => {
      if (typing && !goesOn(typing)) clear();
    });
  });

  function clear(): void {
    typing = null;
    own = null;
    bad = "";
  }

  const ask = (text: string): FormArgs => ({ form: "editor", path: `edit.${of}`, kind: "num", text });

  function use(v: number): void {
    if (typing) typing.given = v;
    editing.change(i, { [of]: v });
  }

  // (the box tells its words before its input event)
  function keep(text: string): void {
    if (!goesOn(typing)) typing = { made: editing.made, given: value };
    own = text;
  }

  function typed(text: string): void {
    keep(text);
    const now = typing;
    void inTurn(async () => {
      const answer = await call("form_typed", ask(text));
      if (!goesOn(now)) return;
      bad = answer.do === "bad" ? answer.words : "";
      if (answer.do === "use") use(answer.value as number);
    });
  }

  function leave(): void {
    const text = own;
    if (text === null) return;
    const now = typing;
    void inTurn(async () => {
      const answer = await call("form_left", ask(text));
      if (goesOn(now)) {
        if (typeof answer.value === "number") {
          use(answer.value);
          if (answer.say) editing.eq.say(answer.say);
        }
        if (own === text) clear();
      }
      if (of === "gain") editing.fit();
    });
  }
</script>

<NumberBox
  bind:value={() => own ?? textOf(of, value), keep}
  {name}
  {bad}
  {tooltip}
  {disabled}
  width={of === "gain" ? 58 : 60}
  data-guide={`${guide}:${i + 1}`}
  data-help="#sliders"
  oninput={(e) => typed(e.currentTarget.value)}
  onblur={leave}
  onkeydown={(e) => {
    if (e.key === "Enter") leave();
  }}
/>
