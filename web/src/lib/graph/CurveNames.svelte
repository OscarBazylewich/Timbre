<!-- The names of the graph's curves in a line over it (never on the curves), each after a short line in its colour and
     style, then an eye: a click on a name takes its curve out of the graph, or puts it back (a hidden name is gray, its
     eye crossed out). A preview and an EQ to compare have a ✕ after it. More lines when they need them; a name longer
     than the line ends in "…", whole in its tooltip. -->
<script lang="ts">
  import type { DataAttributes } from "../ui/attrs";
  import Icon from "../ui/Icon.svelte";
  import { tip } from "../ui/tooltip";
  import type { Curve } from "./drawing";

  interface Props extends DataAttributes {
    curves: readonly Curve[];
    ontoggle: (key: string) => void;
    onremove?: (key: string) => void;
    /** what the names of its controls begin with, for the Guide: the floating copy has its own */
    guide?: string;
  }
  let { curves, ontoggle, onremove, guide = "curve", ...data }: Props = $props();

  // (a key can hold any name: the Guide's names have no spaces)
  const named = (key: string) => key.replace(/\s+/g, "-");

  /** The tooltip follows whether the name is cut, which changes with the window's width. */
  function whole(el: HTMLElement, c: Curve) {
    let now = c;
    const words = () => {
      const cut = el.scrollWidth > el.clientWidth;
      return `${cut ? `${now.name}. ` : ""}Click to ${now.hidden ? "show" : "hide"}`;
    };
    const tooltip = tip(el.parentElement!, words()) as { update?: (words: string) => void; destroy?: () => void };
    const say = () => tooltip.update?.(words());
    const watch = typeof ResizeObserver === "undefined" ? null : new ResizeObserver(say);
    watch?.observe(el);
    return {
      update(next: Curve) {
        // (a held handle draws the curves again and again: their names, the same, aren't measured each time)
        const same = next.name === now.name && next.hidden === now.hidden;
        now = next;
        if (!same) say();
      },
      destroy() {
        watch?.disconnect();
        tooltip.destroy?.();
      },
    };
  }
</script>

<div class="names" role="group" aria-label="Curves" {...data}>
  {#each curves as c (c.key)}
    <span class="one" class:off={c.hidden}>
      <button
        type="button"
        class="name"
        aria-pressed={!c.hidden}
        data-guide={`${guide}-name:${named(c.key)}`}
        onclick={() => ontoggle(c.key)}
      >
        <svg class="key" width="20" height="4" aria-hidden="true">
          <line
            x1="0"
            x2="20"
            y1="2"
            y2="2"
            stroke-width={Math.max(1, c.width)}
            stroke-dasharray={c.dash}
            style:stroke={c.hidden ? "var(--muted)" : c.colour}
          />
        </svg>
        <span class="words" use:whole={c}>{c.name}</span>
        <Icon name={c.hidden ? "hide" : "view"} class="eye" />
      </button>
      {#if c.remove && onremove}
        <button
          type="button"
          class="x"
          aria-label={`${c.remove}: ${c.name}`}
          use:tip={c.remove}
          data-guide={`${guide}-remove:${named(c.key)}`}
          onclick={() => onremove(c.key)}><Icon name="close" /></button
        >
      {/if}
    </span>
  {/each}
</div>

<style>
  .names {
    display: flex;
    flex-wrap: wrap;
    gap: 2px 22px;
    min-width: 0;
    font-size: 12px;
  }
  .one {
    display: inline-flex;
    align-items: center;
    max-width: 100%;
    min-width: 0;
  }
  button {
    padding: 0;
    border: 0;
    background: none;
    color: inherit;
    font: inherit;
    cursor: default;
  }
  .name {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
    height: 24px;
    color: var(--ink2);
  }
  .key {
    flex: none;
  }
  .words {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .off .words {
    color: var(--muted);
  }
  .name :global(.eye) {
    flex: none;
    width: 12px;
    height: 12px;
    color: var(--muted);
  }
  .name:hover :global(.eye) {
    color: var(--ink);
  }
  .x {
    display: grid;
    flex: none;
    place-items: center;
    width: 18px;
    height: 18px;
    margin-left: 2px;
    border-radius: 4px;
    color: var(--muted);
  }
  .x:hover {
    background: var(--field-hover);
    color: var(--ink);
  }
  .x > :global(svg) {
    width: 9px;
    height: 9px;
  }
</style>
