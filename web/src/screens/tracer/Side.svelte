<!-- The side: the steps' tabs, the step's part under them (steps\Axes, Trace and Save.svelte, found when the page is
     built; steps\Foot.svelte, where there is one, shows under each step), and the message line, in sight on each tab. -->
<script lang="ts" module>
  import type { Component } from "svelte";
  import type { Tracer } from "./tracer.svelte";

  type Part = Component<{ tracer: Tracer }>;
  const parts = import.meta.glob<Part>("./steps/{Axes,Trace,Save,Foot}.svelte", { eager: true, import: "default" });
  const part = (name: string): Part | undefined => parts[`./steps/${name}.svelte`];
  const STEPS = [part("Axes"), part("Trace"), part("Save")];
  const Foot = part("Foot");
</script>

<script lang="ts">
  import ScrollArea from "../../lib/ui/ScrollArea.svelte";
  import { noFocus } from "./no-focus";

  let { tracer }: { tracer: Tracer } = $props();
  const s = $derived(tracer.state);
  const NAMES = ["Axes", "Trace", "Save"];
  /** The tab in sight and, while the Guide shows another, yours. */
  const tabs = $derived([...new Set([tracer.staged?.yours ?? tracer.tab, tracer.tab])]);
  /** 1 Axes' own note says it already: the line is then a screen reader's only, which hears its changes. */
  const above = $derived(Boolean(s?.status) && tracer.tab === 0 && s?.axis_note === s?.status);
</script>

<aside class="side">
  <div class="steps" use:noFocus inert={tracer.busy}>
    <div class="tabs" role="tablist" aria-label="Steps" data-guide="trace-tabs">
      {#each NAMES as name, i (i)}
        <button
          type="button"
          class={["tab", tracer.tab === i && "selected"]}
          role="tab"
          tabindex="-1"
          aria-selected={tracer.tab === i}
          data-guide={`trace-tab-${name.toLowerCase()}`}
          onclick={() => tracer.go("trace_set", { what: "tab", value: i })}><i>{i + 1}</i>{name}</button
        >
      {/each}
    </div>
    <ScrollArea side={12}>
      <div class="step" role="tabpanel" aria-label={NAMES[tracer.tab]}>
        {#each tabs as i (i)}
          {@const Step = STEPS[i]}
          <div hidden={i !== tracer.tab}>{#if Step}<Step {tracer} />{/if}</div>
        {/each}
        {#if Foot}<Foot {tracer} />{/if}
      </div>
    </ScrollArea>
  </div>
  <p class={["status small muted", above && "said-above"]} role="status">{s?.status ?? ""}</p>
</aside>

<style>
  .side {
    display: flex;
    flex-direction: column;
    gap: 10px;
    min-height: 0;
  }
  .steps {
    display: flex;
    flex: 1;
    flex-direction: column;
    gap: 14px;
    min-height: 0;
  }
  .steps[inert] {
    opacity: 0.5;
  }
  /* (the scroll bar's room is in the gap at the window's right edge: the step is as wide as the tabs) */
  .steps > :global(.scroll-area) {
    flex: 1;
    margin-right: -14px;
  }
  .tabs {
    display: flex;
  }
  .tab {
    flex: 1;
    justify-content: center;
  }
  .tab > i {
    margin: 0 7px 0 0;
  }
  .status {
    overflow-wrap: anywhere;
    white-space: pre-line;
  }
  .status:empty {
    display: none;
  }
  .said-above {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
  }
</style>
