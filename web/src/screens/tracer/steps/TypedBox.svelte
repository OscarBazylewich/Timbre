<!-- A box of the side that sends what you type. It keeps your words while it has the focus, also those of a value that
     isn't used (its red line, the reason as its tooltip); at any other time it shows the tracer's value. Left (or
     Enter, or its step gone from sight), a value past its limits goes to the limit. -->
<script lang="ts">
  import { onDestroy, tick, untrack } from "svelte";
  import type { HTMLInputAttributes } from "svelte/elements";
  import type { TraceAnswer } from "../../../lib/api/types/TraceAnswer.gen";
  import Field from "../../../lib/ui/Field.svelte";

  interface Props extends Omit<HTMLInputAttributes, "class" | "value" | "size"> {
    value: string;
    /** the tracer's state it came with (its `rev`) */
    rev: number;
    typed: (text: string) => Promise<TraceAnswer | null>;
    left?: (text: string) => Promise<TraceAnswer | null>;
    /** Your words go when the tracer changes the value by itself, also while you type (a curve's name: its row can be
     * another curve's then). Else they stay until the box is left, as 1.7.17's value boxes and Name do. */
    follows?: boolean;
    /** Another number: a click put the value back to its default, and your words go, also while you type. */
    back?: number;
    name?: string;
    placeholder?: string;
    tooltip?: string;
    width?: number;
  }
  let { value, rev, typed, left, follows = false, back = 0, onfocus, ...rest }: Props = $props();

  /** Your words; null: the tracer's value shows. */
  let own = $state<string | null>(null);
  let bad = $state("");
  /** The state in which a value that isn't used was left: it stays to be put right until the tracer changes. */
  let until = $state(Infinity);
  let focused = false;
  let sent: Promise<unknown> = Promise.resolve();
  /** How many of your words' answers are still to come. */
  let waits = $state(0);
  /** The tracer's value as your words began, then with their last answer: another one is the tracer's own change. */
  let known = "";

  $effect(() => {
    if (rev > until && !focused) clear();
  });

  $effect(() => {
    if (follows && own !== null && !waits && value !== known) clear();
  });

  let seen = untrack(() => back);
  $effect(() => {
    if (back === seen) return;
    seen = back;
    clear();
  });

  // (the box tells its words before its input event, and effects run between the two)
  function type(text: string) {
    if (own === null) known = value;
    own = text;
  }

  function clear() {
    own = null;
    bad = "";
    until = Infinity;
  }

  async function send(text: string) {
    until = Infinity;
    type(text);
    waits++;
    const answer = typed(text);
    sent = Promise.all([sent, answer]);
    const a = await answer;
    // (words that are gone meanwhile mark nothing)
    if (a && own !== null) bad = a.bad ?? "";
    // (a value in a list is the old one until the page is drawn anew)
    await tick();
    known = value;
    waits--;
  }

  async function leave() {
    const text = own;
    if (text === null) return;
    // (words sent together with others come with those: all of them are in before the tracer's value shows)
    await sent;
    if (own !== text) return;
    const a = await left?.(text);
    if (own !== text) return;
    if (bad && Number.isNaN(Number(text.trim().replace(",", ".")))) until = a?.state.rev ?? Infinity;
    else clear();
  }

  onDestroy(() => {
    if (own !== null) void left?.(own);
  });
</script>

<Field
  bind:value={() => own ?? value, type}
  {bad}
  {...rest}
  oninput={(e) => send(e.currentTarget.value)}
  onfocus={(e) => {
    focused = true;
    onfocus?.(e);
  }}
  onblur={() => {
    focused = false;
    void leave();
  }}
  onkeydown={(e) => {
    if (e.key === "Enter") void leave();
  }}
/>
