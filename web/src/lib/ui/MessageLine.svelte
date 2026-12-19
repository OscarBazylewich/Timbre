<!-- A window's message line, in its footer: what was just done, in plain words, cut at its edge (its tooltip whole),
     with Undo beside it when it can be undone (Undo puts it back and clears the line). Undo keeps its room while
     hidden, so the line never grows and nothing above it moves. say(): message.ts's times. -->
<script lang="ts">
  import { onDestroy } from "svelte";
  import Icon from "./Icon.svelte";
  import { messageMs } from "./message";
  import { tip } from "./tooltip";
  import type { DataAttributes } from "./attrs";

  let { ...data }: DataAttributes = $props();
  let text = $state("");
  let undoFn = $state<(() => void) | null>(null);
  let timer: ReturnType<typeof setTimeout> | undefined;

  /** words for messageMs's time (0: until the next message); undo: what Undo does (none: no Undo). */
  export function say(words: string, ms?: number | null, undo?: () => void) {
    text = words;
    undoFn = words && undo ? undo : null;
    clearTimeout(timer);
    const t = messageMs(words, ms, Boolean(undo));
    if (t) timer = setTimeout(() => say("", 0), t);
  }

  /** The words shown now. */
  export function shown(): string {
    return text;
  }

  function undo() {
    const fn = undoFn;
    say("", 0);
    fn?.();
  }

  onDestroy(() => clearTimeout(timer));
</script>

<div class="message-line" {...data}>
  <span class="words muted" use:tip={text}>{text}</span>
  <button
    type="button"
    class="btn quiet undo"
    class:gone={!undoFn}
    aria-hidden={undoFn ? undefined : "true"}
    tabindex={undoFn ? 0 : -1}
    onclick={undo}><Icon name="undo" />Undo</button
  >
</div>

<style>
  .message-line {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
  }
  .words {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .gone {
    visibility: hidden;
  }
</style>
