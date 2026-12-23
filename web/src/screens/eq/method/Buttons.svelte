<!-- The way's main button, what is beside it, and Cancel at the row's end while a calculation goes on (never in
     Calculate's place: a double-click would cancel the one it began); its progress under them, with either way. A
     button with the focus that goes gives it to the one that takes over, and gets it back. Choose keeps them in sight
     at the panel's bottom. -->
<script lang="ts">
  import { tick, untrack } from "svelte";
  import { Button, tell } from "../../../lib/ui";
  import { editingOf } from "../filters/editing.svelte";
  import type { Method } from "./way.svelte";

  let { method, ontext }: { method: Method; ontext: () => void } = $props();
  const { way, source, job } = $derived(method.seen);

  let calculate = $state<HTMLButtonElement>();
  let start = $state<HTMLButtonElement>();
  let add = $state<HTMLButtonElement>();
  let cancel = $state<HTMLButtonElement>();

  // (the floating graph never lies over Cancel)
  $effect(() => {
    const editing = editingOf(method.eq);
    editing.cancel = cancel ?? null;
    return () => (editing.cancel = null);
  });

  const has = (el: HTMLElement | undefined) => el !== undefined && document.activeElement === el;

  // (before the page changes: a button that turns off or goes loses the focus with it)
  let was = false;
  $effect.pre(() => {
    const { running } = job;
    if (running === was) return;
    was = running;
    untrack(() => {
      if (running && has(calculate)) void tick().then(() => cancel?.focus());
      if (!running && has(cancel)) void tick().then(() => (way === "hand" ? start : calculate)?.focus());
    });
  });

  function run(): void {
    if (method.missing) tell(calculate ?? null, method.missing);
    else void method.calculate();
  }

  async function begin(): Promise<void> {
    if (!(await method.start(start))) ontext();
  }

  /** The Start button, for what is chosen in Start from. */
  export function startButton(): HTMLElement | undefined {
    return start;
  }

  /** One of them has the focus. */
  export function focused(): boolean {
    return [calculate, start, add, cancel].some(has);
  }

  const file = $derived(source === "file");
  const words = $derived(file ? "Import an EQ file" : "Start");
</script>

<div class="row">
  {#if way === "auto"}
    <Button bind:el={calculate} kind="accent" icon="run" class="main" disabled={job.running} data-guide="calculate" onclick={run}
      >Calculate</Button
    >
  {:else}
    <Button
      bind:el={start}
      kind="accent"
      icon={file ? "import" : "edit"}
      class="main"
      name={`${words} (Manual)`}
      data-guide="hand-start"
      data-help="#hand-start"
      onclick={() => void begin()}>{words}</Button
    >
    {#if source === "empty"}
      <Button
        bind:el={add}
        icon="add"
        tooltip="Add a 1 kHz peak (starts a manual EQ if needed)"
        data-guide="hand-add"
        data-help="#hand-add"
        onclick={() => method.addFilter()}>Add filter</Button
      >
    {/if}
  {/if}
  {#if job.running}
    <Button bind:el={cancel} icon="cancel" data-guide="cancel" onclick={() => method.cancel()}>Cancel</Button>
  {/if}
</div>
{#if job.running}
  <div
    class="progress"
    role="progressbar"
    aria-label="Calculate"
    aria-valuemin="0"
    aria-valuemax={job.total}
    aria-valuenow={job.done}
    data-guide="progress"
  >
    <span style:width={`${(100 * job.done) / job.total}%`}></span>
  </div>
{/if}
{#if job.line}<p class="line" data-guide="progress-line">{job.line}</p>{/if}

<style>
  .row {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
  .row > :global(.main) {
    min-width: 120px;
  }
  .progress {
    margin-top: 12px;
  }
  .line {
    margin-top: 6px;
    color: var(--ink2);
    font-size: 12px;
    line-height: 18px;
  }
</style>
