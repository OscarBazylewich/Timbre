<!-- The tracer (demo J's Trace a graph image): a picture of a frequency response graph with its axes' lines and its
     curves, and the three steps beside it. Its title bar is Windows' own. Everything it shows is Rust's
     (tracer.svelte.ts); it opens as it was left. -->
<script lang="ts">
  import { onMount } from "svelte";
  import { fault } from "../../lib/api/faults";
  import Dialog from "../../lib/ui/Dialog.svelte";
  import { anyPopupOpen } from "../../lib/ui/popups";
  import { windowLabel } from "../../window-label";
  import DropZone from "./DropZone.svelte";
  import MessageBox from "./MessageBox.svelte";
  import Side from "./Side.svelte";
  import Stage from "./Stage.svelte";
  import TopRow from "./TopRow.svelte";
  import { onFileDrop } from "./drops";
  import { keyDown, keyUp } from "./keys";
  import { Tracer } from "./tracer.svelte";

  const tracer = new Tracer();
  const boxed = $derived(tracer.boxes[0]);
  const asked = $derived(tracer.question);

  // (the tracer's Guide: lib\guide\steps\tracer\start.ts, whose default function gets the tracer)
  const guides = import.meta.glob<(tracer: Tracer) => Promise<unknown>>("../../lib/guide/steps/tracer/start.ts", {
    import: "default",
  });
  let starting = false;
  async function guide() {
    // (a second click, while the steps' code loads or the sample graph opens)
    if (starting) return;
    starting = true;
    try {
      for (const load of Object.values(guides)) await (await load())(tracer);
    } catch (e) {
      fault("The Guide couldn't start", e);
      tracer.noGuide();
    } finally {
      starting = false;
    }
  }

  onMount(() => {
    void tracer.start();
    const stop = onFileDrop(windowLabel(), ([path]) => {
      // (a box or a question first, as with any click)
      if (!anyPopupOpen()) void tracer.go("trace_load", { from: "drop", path });
    });
    return () => {
      stop();
      tracer.stop();
    };
  });

  function letGo() {
    tracer.space = false;
  }
</script>

<svelte:window
  onkeydown={(e) => keyDown(tracer, e)}
  onkeyup={(e) => keyUp(tracer, e)}
  onblur={letGo}
  onfocus={() => tracer.refresh()}
/>

<main class="tracer">
  <TopRow {tracer} onguide={guide} />
  {#if tracer.state}
    <div class="parts">
      {#if tracer.hasPicture}<Stage {tracer} />{:else}<DropZone {tracer} />{/if}
      <Side {tracer} />
    </div>
  {:else if tracer.failed}
    <p class="failed" role="alert">{tracer.failed}</p>
  {/if}
</main>

{#if boxed}
  {#key boxed}<MessageBox title={boxed.title} words={boxed.words} onclose={() => tracer.boxRead()} />{/key}
{:else if asked}
  <!-- (red, and No the safe default: the curves can't be had back) -->
  <Dialog
    open
    danger
    title={asked.title}
    verb={asked.yes}
    cancel={asked.no}
    onverb={() => asked.answer(true)}
    oncancel={() => asked.answer(false)}><p>{asked.words}</p></Dialog
  >
{/if}

<style>
  .tracer {
    display: flex;
    flex-direction: column;
    gap: 12px;
    height: 100%;
    padding: 14px 18px 18px;
  }
  .parts {
    display: grid;
    flex: 1;
    grid-template: minmax(0, 1fr) / minmax(0, 1fr) 340px;
    gap: 22px;
    min-height: 0;
  }
  .failed {
    margin: auto;
    text-align: center;
  }
</style>
