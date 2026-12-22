<!-- The Guide's list of steps, under the card's step button or over it: every step by chapter, the one now in bold and
     in the middle, and at its foot Play all steps and the speed of the demos. ↑ ↓ Home End Page Up/Down move, Enter or
     Space opens the step, Tab goes to the foot, Esc closes the list. -->
<script lang="ts">
  import { onMount } from "svelte";
  import Check from "../ui/Check.svelte";
  import { tip } from "../ui/tooltip";
  import { SPEED_WORDS, type Guide } from "./guide.svelte";
  import type { Step } from "./index";
  import { windowSize } from "./measure";
  import { EDGE } from "./place";

  let { guide }: { guide: Guide } = $props();

  const NOT_NOW = "Not available now (e.g., no result yet): this step or the nearest available one opens";
  const chapters = $derived.by(() => {
    const out: { name: string; steps: { s: Step; i: number; ready: boolean }[] }[] = [];
    guide.steps.forEach((s, i) => {
      if (out.at(-1)?.name !== s.chapter || !out.length) out.push({ name: s.chapter, steps: [] });
      out.at(-1)!.steps.push({ s, i, ready: guide.ready(s) });
    });
    return out;
  });

  let rows = $state<HTMLElement>();
  let active = $state(0);
  let place = $state.raw({ x: 0, y: 0, width: 0, height: 0 });

  function show(i: number, block: "nearest" | "center" = "nearest") {
    active = Math.max(0, Math.min(guide.steps.length - 1, i));
    rows?.querySelector(`#guide-step-${active}`)?.scrollIntoView?.({ block });
  }
  function choose(i: number) {
    guide.setAll(false);
    guide.closeList();
    void guide.go(i);
  }

  onMount(() => {
    active = guide.i;
    const el = guide.listEl!;
    const card = guide.cardEl!.getBoundingClientRect();
    const button = guide.cardEl!.querySelector("[data-guide='guide-steps']")!.getBoundingClientRect();
    const win = windowSize();
    // (as wide as its longest row, at least nearly the card's width)
    const width = Math.min(Math.max(card.width - 16, el.offsetWidth), win.width - 16);
    const [under, over] = [button.bottom + 4, button.top - 4];
    const [below, above] = [win.height - EDGE - under, over - EDGE];
    const want = el.offsetHeight;
    const down = want <= below || below >= above;
    const height = Math.min(want, down ? below : above, win.height - 16);
    const y = Math.max(EDGE, Math.min(down ? under : over - height, win.height - EDGE - height));
    place = { x: Math.max(EDGE, Math.min(card.left + 8, win.width - width - EDGE)), y, width, height };
    guide.onlistkey = (key) => {
      if (key === "ArrowDown") show(active + 1);
      else if (key === "ArrowUp") show(active - 1);
      else if (key === "Home") show(0);
      else if (key === "End") show(guide.steps.length - 1);
      else if (key === "PageDown") show(active + 8);
      else if (key === "PageUp") show(active - 8);
      else if (key === "Enter" || key === " ") choose(active);
    };
    rows!.focus({ preventScroll: true });
    // (once it has its height)
    requestAnimationFrame(() => {
      show(active, "center");
      guide.mark();
    });
    return () => (guide.onlistkey = null);
  });
</script>

<div
  bind:this={guide.listEl}
  class="menu guide-steps"
  role="dialog"
  aria-label="Steps"
  style:left={`${place.x}px`}
  style:top={`${place.y}px`}
  style:width={place.width ? `${place.width}px` : undefined}
  style:height={place.height ? `${place.height}px` : undefined}
>
  <div
    bind:this={rows}
    class="rows"
    role="listbox"
    aria-label="Steps"
    tabindex="0"
    aria-activedescendant={`guide-step-${active}`}
  >
    {#each chapters as chapter, c (c)}
      <div role="group" aria-label={chapter.name}>
        <div class="mi strong head" aria-hidden="true">{chapter.name}</div>
        {#each chapter.steps as { s, i, ready } (i)}
          <!-- svelte-ignore a11y_click_events_have_key_events (the keys are the list's: it marks a row by
               aria-activedescendant) -->
          <div
            id={`guide-step-${i}`}
            class={["mi", i === guide.i && "now", i === active && "active", !ready && "gray"]}
            role="option"
            aria-selected={i === guide.i}
            tabindex="-1"
            use:tip={ready ? undefined : NOT_NOW}
            onpointermove={() => (active = i)}
            onclick={() => choose(i)}
          >
            <span class="n">{i + 1}</span>
            <span class="grow">{s.title}{#if s.demo || s.altDemo}<span class="demo">{" · demo"}</span>{/if}</span>
          </div>
        {/each}
      </div>
    {/each}
  </div>
  <div class="msep"></div>
  <div class="foot">
    <Check
      text="Play all steps"
      checked={guide.all}
      onchange={(e) => guide.setAll(e.currentTarget.checked)}
      data-guide="guide-play-all"
    />
    <label class="speed">
      <span>Speed</span>
      <input
        class="slider"
        type="range"
        min="0"
        max={SPEED_WORDS.length - 1}
        step="1"
        value={guide.speed}
        style:--v={`${(guide.speed / (SPEED_WORDS.length - 1)) * 100}%`}
        aria-label="Demo speed"
        aria-valuetext={SPEED_WORDS[guide.speed]}
        data-guide="guide-speed"
        oninput={(e) => guide.setSpeed(e.currentTarget.valueAsNumber)}
      />
      <span class="value">{SPEED_WORDS[guide.speed]}</span>
    </label>
  </div>
</div>

<style>
  .guide-steps {
    position: absolute;
    display: flex;
    flex-direction: column;
    width: max-content;
    max-width: calc(100% - 16px);
    max-height: calc(100% - 16px);
  }
  .rows {
    flex: 1;
    min-height: 0;
    outline: none;
  }
  .mi {
    gap: 10px;
    height: 30px;
  }
  .mi.head {
    height: 32px;
    color: var(--ink);
    font-size: inherit;
  }
  .n {
    width: 18px;
    color: var(--ink2);
    text-align: right;
    font-variant-numeric: tabular-nums;
  }
  .mi.now {
    font-weight: 600;
  }
  .mi.gray,
  .mi.gray .n {
    color: var(--muted);
  }
  .demo {
    color: var(--ink2);
    font-weight: 400;
  }
  .mi.gray .demo {
    color: inherit;
  }
  @media (forced-colors: active) {
    .mi.gray,
    .mi.gray .n {
      color: GrayText;
    }
    .mi.active :is(.n, .demo) {
      color: inherit;
    }
  }
  .foot {
    display: flex;
    flex: none;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    padding: 2px 10px;
    white-space: nowrap;
  }
  .speed {
    display: inline-flex;
    align-items: center;
    gap: 8px;
  }
  .slider {
    width: 90px;
  }
  .value {
    width: 22px;
  }
</style>
