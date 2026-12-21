<!-- Help's contents (demo J's tree): How to make an EQ, Frequent problems, the groups of terms and All settings with
     its groups, each group opened and closed by its chevron (a double-click, ← →). The row that becomes the current one
     opens its page (a click, the arrow keys, Home, End; Enter too). A long row goes on to more lines, never cut; a
     row's tooltip is its words. One element takes the keys (named "Contents"); the current row is its active one.
     Tab into them with no current row makes the first row the current one. -->
<script lang="ts">
  import Icon from "../ui/Icon.svelte";
  import { tip } from "../ui/tooltip";
  import type { Contents, Row, View } from "./contents";

  let { contents, view, changed }: { contents: Contents; view: View; changed: () => void } = $props();

  let tree: HTMLElement | undefined = $state();

  const rowId = (id: string) => `help-row-${id}`;

  function choose(id: string) {
    contents.current = id;
    contents.choose(id);
    tree?.focus({ preventScroll: true });
    changed();
  }

  function toggle(id: string) {
    contents.setGroupOpen(id, !contents.isOpen(id));
    changed();
  }

  /** A click on a row opens its page; on a group's chevron it opens or closes the group only. */
  function click(e: MouseEvent, r: Row) {
    if (r.kind === "group" && e.target instanceof Element && e.target.closest(".chev")) toggle(r.id);
    else choose(r.id);
  }

  function dblclick(e: MouseEvent, r: Row) {
    if (r.kind === "group" && !(e.target instanceof Element && e.target.closest(".chev"))) toggle(r.id);
  }

  function keydown(e: KeyboardEvent) {
    if (e.ctrlKey || e.altKey || e.metaKey) return;
    if (contents.key(e.key === "NumpadEnter" ? "Enter" : e.key)) {
      e.preventDefault();
      changed();
    }
  }

  // (the contents given the focus by the keys with no current row: the first row becomes the current one, as Qt's
  // tree on a Tab; a press of the pointer in them gives the focus with none, as Qt's on a click)
  let pressing = false;
  function press() {
    pressing = true;
  }
  function focus(e: FocusEvent) {
    if (e.target === tree && !pressing && contents.focusIn()) changed();
  }
  $effect(() => {
    const up = () => {
      pressing = false;
    };
    window.addEventListener("pointerup", up, true);
    window.addEventListener("pointercancel", up, true);
    return () => {
      window.removeEventListener("pointerup", up, true);
      window.removeEventListener("pointercancel", up, true);
    };
  });

  // (the current row brought in sight each time one is made the current one, as Qt's tree scrolls to it: also when a
  // search or a link chose it. A group opened or closed leaves the contents where they were)
  let seen = 0;
  $effect(() => {
    const n = view.picked;
    const id = view.current;
    if (!tree || n === seen) return;
    seen = n;
    if (id) tree.querySelector(`#${CSS.escape(rowId(id))}`)?.scrollIntoView?.({ block: "nearest" });
  });
</script>

<div
  bind:this={tree}
  class="tree"
  role="tree"
  aria-label="Contents"
  tabindex="0"
  data-guide="help-contents"
  data-own-focus
  aria-activedescendant={view.current && view.rows.some((r) => r.id === view.current) ? rowId(view.current) : undefined}
  onkeydown={keydown}
  onfocus={focus}
  onpointerdown={press}
>
  {#each view.rows as r (r.id)}
    <!-- (the tree takes the keys for its rows: the current row is its active one) -->
    <!-- svelte-ignore a11y_click_events_have_key_events -->
    <div
      class={["tr", `d${r.depth}`, r.kind, r.id === view.current && "current"]}
      id={rowId(r.id)}
      role="treeitem"
      aria-level={r.depth + 1}
      aria-expanded={r.kind === "group" ? r.open : undefined}
      aria-selected={r.id === view.current}
      tabindex="-1"
      data-row={r.id}
      use:tip={r.title}
      onclick={(e) => click(e, r)}
      ondblclick={(e) => dblclick(e, r)}
    >
      {#if r.kind === "group"}
        <span class={["chev", r.open && "open"]} aria-hidden="true"><Icon name="chevron_right" /></span>
      {:else}
        <span class="nochev"></span>
      {/if}
      <span class="words">{r.title}</span>
    </div>
  {/each}
</div>

<style>
  .tree {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    overflow-x: hidden;
    padding: 2px 4px 2px 0;
  }
  .tr {
    display: flex;
    align-items: flex-start;
    gap: 8px;
    min-height: 30px;
    padding: 6px 8px 6px 6px;
    border-radius: 6px;
    font-weight: 500;
    line-height: 18px;
    cursor: default;
    user-select: none;
  }
  .tr.d1 {
    padding-left: 24px;
  }
  .tr.d2 {
    padding-left: 42px;
  }
  .tr.entry {
    font-weight: 400;
    color: var(--ink2);
  }
  .tr:hover {
    background: var(--subtle-hover);
  }
  .tr.current {
    background: var(--tint);
    color: var(--accent-text);
  }
  .words {
    min-width: 0;
    overflow-wrap: anywhere;
  }
  .chev,
  .nochev {
    flex: none;
    width: 11px;
    height: 18px;
    display: grid;
    place-items: center;
    color: var(--muted);
  }
  .chev :global(svg.i) {
    width: 11px;
    height: 11px;
    transition: transform 0.1s;
  }
  .chev.open :global(svg.i) {
    transform: rotate(90deg);
  }
  /* (the ring on the current row while the keys are in use in this window: theme\focus.css's colours) */
  :global(html[data-keys]:not([data-guide-shows])) .tree:focus-visible .tr.current {
    outline: 2px solid var(--focus-outer);
    outline-offset: -2px;
    box-shadow: inset 0 0 0 3px var(--focus-inner);
  }
  @media (forced-colors: active) {
    .tr.current {
      background: Highlight;
      color: HighlightText;
      forced-color-adjust: none;
    }
  }
</style>
