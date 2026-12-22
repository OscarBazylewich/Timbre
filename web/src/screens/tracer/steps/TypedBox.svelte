<!-- A box of the side that sends what you type. It keeps your words while it has the focus, also those of a value that
     isn't used (its red line, the reason as its tooltip); at any other time it shows the tracer's value. Left (or
     Enter, or its step gone from sight), a value past its limits goes to the limit. -->
<script lang="ts">
  import { onDestroy } from "svelte";
  import type { HTMLInputAttributes } from "svelte/elements";
  import type { TraceAnswer } from "../../../lib/api/types/TraceAnswer.gen";
  import Field from "../../../lib/ui/Field.svelte";

  interface Props extends Omit<HTMLInputAttributes, "class" | "value" | "size"> {
    value: string;
    /** the tracer's state it came with (its `rev`) */
    rev: number;
    typed: (text: string) => Promise<TraceAnswer | null>;
    left?: (text: string) => Promise<TraceAnswer | null>;
    name?: string;
    placeholder?: string;
    tooltip?: string;
    width?: number;
  }
  let { value, rev, typed, left, onfocus, ...rest }: Props = $props();

  /** Your words; null: the tracer's value shows. */
  let own = $state<string | null>(null);
  let bad = $state("");
  /** The state in which a value that isn't used was left: it stays to be put right until the tracer changes. */
  let until = $state(Infinity);
  let focused = false;
  let sent: Promise<unknown> = Promise.resolve();

  $effect(() => {
    if (rev > until && !focused) clear();
  });

  function clear() {
    own = null;
    bad = "";
    until = Infinity;
  }

  async function send(text: string) {
    until = Infinity;
    own = text;
    const answer = typed(text);
    sent = Promise.all([sent, answer]);
    const a = await answer;
    if (a) bad = a.bad ?? "";
  }

  async function leave() {
    const text = own;
    if (text === null) return;
    // (words sent together with others come with those: all of them are in before the tracer's value shows)
    await sent;
    const a = await left?.(text);
    if (own !== text) return;
    if (bad && !Number.isFinite(Number(text.trim().replace(",", ".")))) until = a?.state.rev ?? Infinity;
    else clear();
  }

  onDestroy(() => {
    if (own !== null) void left?.(own);
  });
</script>

<Field
  bind:value={() => own ?? value, (v) => (own = v)}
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
