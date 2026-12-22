<!-- A window's message line, in its footer: what was just done, in plain words, cut at its edge (its tooltip whole),
     with Undo beside it when it can be undone (Undo puts it back and clears the line). Undo keeps its room while
     hidden, so the line never grows and nothing above it moves. say(): message.ts's times. An Undo that goes (pressed, or
     its time over) while it has the focus gives it back to the control that had it, or to the line. -->
<script lang="ts">
  import { onDestroy } from "svelte";
  import { usable } from "./focus-back";
  import Icon from "./Icon.svelte";
  import { messageMs } from "./message";
  import { tip } from "./tooltip";
  import type { DataAttributes } from "./attrs";

  let { ...data }: DataAttributes = $props();
  let text = $state("");
  let undoFn = $state<(() => void) | null>(null);
  let line = $state<HTMLElement>();
  let button = $state<HTMLElement>();
  /** What had the focus before Undo. */
  let before: Element | null = null;
  let timer: ReturnType<typeof setTimeout> | undefined;

  /** words for messageMs's time (0: until the next message); undo: what Undo does (none: no Undo). */
  export function say(words: string, ms?: number | null, undo?: () => void) {
    text = words;
    undoFn = words && undo ? undo : null;
    if (!undoFn && button && document.activeElement === button) (usable(before) ? before : line)?.focus({ preventScroll: true });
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

<div bind:this={line} class="message-line" tabindex="-1" {...data}>
  <span class="words muted" use:tip={text}>{text}</span>
  <button
    bind:this={button}
    type="button"
    class="btn quiet undo"
    class:gone={!undoFn}
    aria-hidden={undoFn ? undefined : "true"}
    tabindex={undoFn ? 0 : -1}
    onfocus={(e) => (before = e.relatedTarget as Element | null)}
    onclick={undo}><Icon name="undo" />Undo</button
  >
</div>

<style>
  .message-line {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
    outline: none;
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
