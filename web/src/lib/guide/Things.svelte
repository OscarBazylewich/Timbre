<!-- What a demo shows over the page: a list and a menu as the real ones look (lib\ui's Select and Menu), a window of the
     app in a frame, a message, a kept graph. Only looked at: nothing in them takes a click, a key or the focus. -->
<script lang="ts">
  import Icon from "../ui/Icon.svelte";
  import type { Guide } from "./guide.svelte";
  import { sized } from "./measure";

  let { guide }: { guide: Guide } = $props();

  const px = (n: number | undefined) => (n === undefined ? undefined : `${n}px`);
</script>

{#each guide.things as t (t.id)}
  {@const w = t.what}
  {#if w.kind === "list" || w.kind === "menu"}
    <div
      bind:this={t.el}
      class={["menu", "rows-of", w.kind]}
      style:left={px(t.at?.x)}
      style:top={px(t.at?.y)}
      style:min-width={px(t.width)}
      data-shown={w.kind}
      inert
    >
      {#if w.kind === "list" && w.long}
        <span class="textbox search">
          <Icon name="find" />
          <span class={["typed", !w.search && "none"]}>{w.search || "Search…"}</span>
        </span>
      {/if}
      <div class="rows">
        {#each w.rows as row, i (i)}
          {#if !row}
            <div class="msep"></div>
          {:else}
            {@const on = w.kind === "list" ? i === w.chosen : Boolean(row.checked)}
            <div
              class={["mi", i === t.marked && "active", on && "selected", row.disabled && "disabled"]}
              data-row={i}
            >
              <span class="grow">{row.text}</span>
              {#if row.end || on || row.more}
                <span class="end">
                  {row.end ?? ""}
                  {#if on}<Icon name="check" class="tick" />{/if}
                  {#if row.more}<Icon name="chevron_right" />{/if}
                </span>
              {/if}
            </div>
          {/if}
        {/each}
      </div>
    </div>
  {:else if w.kind === "window"}
    <div
      bind:this={t.el}
      class="win guide-window"
      style:left={px(t.at?.x)}
      style:top={px(t.at?.y)}
      style:width={px(t.width)}
      style:max-height={px(t.most)}
      data-shown="window"
      inert
      use:sized={() => guide.grew(t)}
    >
      <div class="win-bar">
        <span class="win-title">{w.title}</span>
        <span class="win-x"><Icon name="close" /></span>
      </div>
      <div class="part">
        <div class="whole" style:height={px(t.height)}><w.part {...w.props} /></div>
      </div>
    </div>
  {:else if w.kind === "note"}
    <p bind:this={t.el} class="notice" style:left={px(t.at?.x)} style:top={px(t.at?.y)} data-shown="note">{w.text}</p>
  {:else if w.kind === "picture"}
    <div
      bind:this={t.el}
      class="picture"
      style:left={px(t.at?.x)}
      style:top={px(t.at?.y)}
      style:width={px(t.width)}
      style:height={px(t.height)}
      data-shown="picture"
      inert
    ></div>
  {/if}
{/each}

<style>
  .rows-of {
    display: flex;
    flex-direction: column;
    gap: 4px;
    width: max-content;
    max-width: calc(100% - 16px);
    max-height: calc(100% - 16px);
  }
  .rows-of > .rows {
    flex: 1;
    min-height: 0;
  }
  .rows-of > .search {
    flex: none;
  }
  .typed {
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .typed.none {
    color: var(--ink2);
  }
  /* (lit as a control is) */
  .guide-window {
    position: absolute;
    outline: 2px solid var(--accent);
    max-height: calc(100% - 16px);
  }
  .part {
    flex: 0 1 auto;
    min-height: 0;
    overflow: hidden auto;
    /* (what is fixed in the window's own page stays in its frame) */
    contain: layout;
  }
  .whole {
    min-height: max-content;
  }
  .notice {
    max-width: min(320px, calc(100% - 16px));
    padding: 8px 14px;
    border-color: var(--accent);
    white-space: pre-line;
    overflow-wrap: anywhere;
  }
  .picture {
    position: absolute;
    overflow: hidden;
    background: var(--bg);
    border: 1px solid var(--accent);
    border-radius: var(--radius-card);
    box-shadow: var(--shadow-notice);
  }
</style>
