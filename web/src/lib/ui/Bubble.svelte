<!-- One bubble (bubbles.svelte.ts): a rounded card in the menus' colour with an 8 px point at its control's middle,
     the words (as wide as they are, wrapping at 380 px), Undo when there is one, then ✕. -->
<script lang="ts">
  import { untrack } from "svelte";
  import Icon from "./Icon.svelte";
  import { tip } from "./tooltip";
  import { closeBubble, undoMessage, type BubbleData } from "./bubbles.svelte";
  import { placeBubble } from "./bubble-place";
  import { inView } from "./dom";
  import { showOnTop } from "./popups";
  import { parts, plainText } from "./words";

  let { data }: { data: BubbleData } = $props();
  let el = $state<HTMLDivElement>();
  let below = $state(true);
  let point = $state<number | null>(null);
  let sizeKey = "";
  let size = { w: 0, h: 0 };

  /** Its place, under or over its control, inside the window. Its size is measured again only when its words,
   * Undo or its point change: it is placed every FOLLOW_MS, and measuring is the slow part. */
  function place() {
    if (!el || !data.open) return;
    let anchor = data.anchor;
    if (anchor && !inView(anchor)) {
      if (data.kind !== "say") {
        closeBubble(data.kind); // (a "do this first" or ⓘ whose control went: it went over the top bar)
        return;
      }
      data.anchor = anchor = null; // (a message stays: at the window's bottom now)
    }
    const key = [plainText(data.words), data.undo !== null, anchor !== null].join("\u0000");
    if (key !== sizeKey) {
      sizeKey = key;
      size = { w: el.offsetWidth, h: el.offsetHeight };
      data.measured += 1;
    }
    const r = anchor?.getBoundingClientRect();
    const box = r ? { left: r.left, top: r.top, width: r.width, height: r.height } : null;
    const win = { w: document.documentElement.clientWidth, h: document.documentElement.clientHeight };
    // (without a control: over the bar that a page keeps at the window's bottom, its data-foot)
    const foot = box ? undefined : [...document.querySelectorAll("[data-foot]")].find(inView);
    if (foot) win.h = Math.min(win.h, foot.getBoundingClientRect().top);
    const p = placeBubble(box, size, win);
    el.style.left = `${p.x}px`;
    el.style.top = `${p.y}px`;
    if (below !== p.below) below = p.below;
    if (point !== p.point) point = p.point;
  }

  $effect(() => {
    void data.shown; // (placed again at each showing)
    const shown = el;
    if (!shown) return;
    data.el = shown;
    data.place = place;
    untrack(() => {
      sizeKey = "";
      showOnTop(shown);
      place();
    });
    return () => {
      if (data.el === shown) {
        data.el = null;
        data.place = null;
      }
    };
  });

  function link(e: MouseEvent, key: string) {
    e.preventDefault();
    data.links?.(key);
  }
</script>

{#if data.open}
  <div
    bind:this={el}
    class={["notice", "bubble", below ? "below" : "above"]}
    popover="manual"
    role="group"
    aria-label={plainText(data.words)}
    data-bubble={data.kind}
    style:--point={point === null ? null : `${point}px`}
  >
    {#if point !== null}<span class="point" aria-hidden="true"></span>{/if}
    <p class="words">
      {#each parts(data.words) as part, i (i)}{#if typeof part === "string"}{part}{:else}<a
            href={`#${part.link}`}
            onclick={(e) => link(e, part.link)}>{part.text}</a
          >{/if}{/each}
    </p>
    {#if data.undo}
      <button type="button" class="btn quiet undo" use:tip={"Undo (Ctrl+Z)"} onclick={undoMessage}
        ><Icon name="undo" />Undo</button
      >
    {/if}
    <button
      type="button"
      class="btn icon-only quiet x"
      aria-label="Close the message"
      use:tip={"Close"}
      onclick={() => closeBubble(data.kind)}><Icon name="close" /></button
    >
  </div>
{/if}

<style>
  .bubble {
    max-width: calc(100vw - 16px);
    align-items: flex-start;
  }
  .words {
    max-width: 380px;
    padding: 5px 0;
    overflow-wrap: anywhere;
    /* (a list in the words has a line for each of its items) */
    white-space: pre-line;
  }
  .undo {
    align-self: center;
    height: 28px;
    padding: 0 10px;
  }
  .x {
    width: 28px;
    height: 28px;
  }
  .x :global(svg.i) {
    width: 12px;
    height: 12px;
  }
  .point {
    position: absolute;
    left: calc(var(--point) - 5.5px);
    width: 11px;
    height: 11px;
    background: var(--menu);
    border: 1px solid var(--line);
    transform: rotate(45deg);
  }
  .below .point {
    top: -6.5px;
    border-right: 0;
    border-bottom: 0;
  }
  .above .point {
    bottom: -6.5px;
    border-left: 0;
    border-top: 0;
  }
</style>
