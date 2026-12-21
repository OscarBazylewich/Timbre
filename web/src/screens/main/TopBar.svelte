<!-- The top bar, which is the window's title bar (SH-TB): the name, the screens, Make an EQ's Guide between two lines,
     Help, then Minimize, Maximize and Close. When it has less room than the names need, the screens and Guide show
     only their symbols, named in their tooltips and for a screen reader; the names come back with SPARE px to spare,
     so a window dragged about that width doesn't flicker between the two. Its empty part and the name are the
     window's (drag, double-click, the window menu: rust\app\src\titlebar.rs); Windows' Snap layouts come from a window
     that Rust puts over Maximize, which says through max-button when the pointer is on it. -->
<script lang="ts" module>
  /** The room to spare (px) before the names come back. */
  export const SPARE = 24;
</script>

<script lang="ts">
  import { onMount } from "svelte";
  import { call, on } from "../../lib/api";
  import { dragRegion } from "../../lib/api/focus-ring";
  import type { Caption } from "../../lib/api/types/Caption.gen";
  import type { MaxButton } from "../../lib/api/types/MaxButton.gen";
  import type { Screen } from "../../lib/api/types/Screen.gen";
  import { Icon, Tabs, tip } from "../../lib/ui";
  import { SCREENS } from "./shell.svelte";
  import "./regions.css";

  interface Props {
    screen: Screen;
    maximized: boolean;
    onscreen: (screen: Screen) => void;
    onguide: () => void;
  }
  let { screen, maximized, onscreen, onguide }: Props = $props();

  let bar = $state<HTMLElement>();
  let named = $state<HTMLElement>();
  let maxBtn = $state<HTMLButtonElement>();
  let narrow = $state(false);
  let over = $state<MaxButton>("out");
  const items = $derived(SCREENS.map((s) => (narrow ? s : { value: s.value, text: s.text })));

  // (the room the names need is measured on a copy of the bar's words that doesn't show: it holds also while only the
  // symbols do, for the screen shown and the font as it is)
  function fit() {
    if (!bar || !named) return;
    const [has, needs] = [bar.clientWidth, named.offsetWidth];
    if (!has) return; // (a bar that isn't laid out keeps its names)
    narrow = narrow ? has < needs + SPARE : has < needs;
  }

  function placeMax() {
    if (!maxBtn) return;
    const r = maxBtn.getBoundingClientRect();
    call("win_max_rect", { x: r.x, y: r.y, w: r.width, h: r.height }).catch(() => {});
  }

  $effect(() => {
    void screen;
    fit();
  });

  onMount(() => {
    const off = on("max-button", (m) => (over = m));
    placeMax();
    window.addEventListener("resize", placeMax);
    const watch = typeof ResizeObserver === "undefined" ? null : new ResizeObserver(fit);
    if (bar) watch?.observe(bar);
    if (named) watch?.observe(named);
    return () => {
      off();
      window.removeEventListener("resize", placeMax);
      watch?.disconnect();
    };
  });

  const caption = (action: Caption) => void call("win_caption", { action }).catch(() => {});
  // (Windows' own title bar never takes the focus from the control you used)
  const keepFocus = (e: MouseEvent) => e.preventDefault();
</script>

<header class="topbar" class:narrow bind:this={bar} use:dragRegion>
  <span class="brand">AutoEQ Studio</span>
  <Tabs
    {items}
    bind:value={() => screen, (v) => v && onscreen(v)}
    name="Screens"
    symbolsOnly={narrow}
    data-guide="screens"
  />
  <div class="end">
    {#if screen === "eq"}
      <span class="line"></span>
      <button
        type="button"
        class="nav-item"
        data-guide="guide"
        aria-label={narrow ? "Guide" : undefined}
        use:tip={narrow ? "Guide" : undefined}
        onclick={onguide}
        >{#if narrow}<Icon name="guide" />{:else}Guide{/if}</button
      >
      <span class="line"></span>
    {/if}
    <button
      type="button"
      class="nav-item"
      data-guide="help"
      onclick={() => void call("help_open", {}).catch(() => {})}>Help</button
    >
    <div class="captions">
      <button
        type="button"
        class="cap"
        tabindex="-1"
        aria-label="Minimize"
        use:tip={"Minimize"}
        onmousedown={keepFocus}
        onclick={() => caption("minimize")}><Icon name="minimize" /></button
      >
      <button
        bind:this={maxBtn}
        type="button"
        class={["cap", over !== "out" && "over", over === "down" && "down"]}
        tabindex="-1"
        aria-label={maximized ? "Restore" : "Maximize"}
        use:tip={maximized ? "Restore" : "Maximize"}
        onmousedown={keepFocus}
        onclick={() => caption("maximize")}><Icon name={maximized ? "restore_down" : "maximize"} /></button
      >
      <button
        type="button"
        class="cap x"
        tabindex="-1"
        aria-label="Close"
        use:tip={"Close"}
        onmousedown={keepFocus}
        onclick={() => caption("close")}><Icon name="close" /></button
      >
    </div>
  </div>
  <div class="named" bind:this={named} aria-hidden="true">
    <span class="brand">AutoEQ Studio</span>
    {#each SCREENS as s (s.value)}<span class="nav-item">{s.text}</span>{/each}
    {#if screen === "eq"}<span class="line"></span><span class="nav-item">Guide</span><span class="line"></span>{/if}
    <span class="nav-item">Help</span>
    <span class="captions"><span class="cap"></span><span class="cap"></span><span class="cap"></span></span>
  </div>
</header>

<style>
  .topbar {
    position: relative;
    display: flex;
    align-items: center;
    height: 48px;
    padding-left: 14px;
    border-bottom: 1px solid var(--line);
    user-select: none;
  }
  .brand {
    margin-right: 24px;
  }
  .topbar :global(.nav) {
    display: flex;
  }
  .end {
    display: flex;
    align-items: center;
    margin-left: auto;
  }
  .line {
    flex: none;
    width: 1px;
    height: 20px;
    margin: 0 4px;
    background: var(--line);
  }
  .captions {
    display: flex;
    margin-left: 12px;
  }
  .cap {
    display: grid;
    place-items: center;
    width: 46px;
    height: 47px;
    padding: 0;
    border: 0;
    background: none;
    color: var(--ink);
    cursor: default;
  }
  .cap:hover,
  .cap.over {
    background: var(--subtle);
  }
  .cap:active,
  .cap.down {
    background: var(--subtle-hover);
    color: var(--ink2);
  }
  /* (Windows' own red for Close, in both looks) */
  .cap.x:hover {
    background: #c42b1c;
    color: #fff;
  }
  .cap.x:active {
    background: #c83c31;
    color: #fff;
  }
  .named {
    position: absolute;
    top: 0;
    left: 0;
    display: flex;
    align-items: center;
    height: 0;
    padding-left: 14px;
    overflow: hidden;
    visibility: hidden;
    pointer-events: none;
  }
  .named > * {
    flex: none;
  }
  /* (demo I: less room between the names in a narrow window; the copy measured has the same, with the symbols too) */
  @media (max-width: 960px) {
    .topbar :global(.nav-item) {
      padding: 0 10px;
    }
    .topbar :global(.nav-item.selected::after) {
      left: 10px;
      right: 10px;
    }
    .brand {
      margin-right: 12px;
    }
  }
  @media (forced-colors: active) {
    .cap:hover,
    .cap.over {
      background: Highlight;
      color: HighlightText;
    }
  }
</style>
