<!-- A menu in demo J's look: rows with words at their right (a state, a hotkey), a tick for what is on, a dot for the
     chosen one of a group, the default item in semibold, notes that can't be chosen, separators, submenus. ↑ ↓ Home End
     move, Enter or Space chooses (and closes the menu, unless the row `stays`), → opens a submenu and ← closes it, Esc
     closes (an open menu takes Esc before a bubble does), a click elsewhere closes the whole menu. -->
<script lang="ts">
  import { onMount } from "svelte";
  import Icon from "./Icon.svelte";
  import Self from "./Menu.svelte";
  import { choosable, placeMenu, type MenuAnchor, type MenuEntry, type MenuItem } from "./menu";
  import { popupOpened, showOnTop } from "./popups";
  import { newId } from "./dom";
  import { tip } from "./tooltip";

  interface Props {
    items: MenuItem[];
    anchor: MenuAnchor;
    onclose: () => void;
    /** its screen-reader name */
    name?: string;
    /** a submenu: opens at its row's right; closeAll closes the whole menu */
    side?: "below" | "right";
    closeAll?: () => void;
    chain?: string;
  }
  let { items, anchor, onclose, name, side = "below", closeAll, chain: chainId }: Props = $props();

  const id = newId("menu");
  const root = $derived(closeAll === undefined);
  const chain = $derived(chainId ?? id);
  // (what had the focus as the menu opened: its button)
  let before: Element | null = null;
  /** The whole menu closes: a choice, Esc or Tab in it, a press elsewhere, the window's blur or size. The focus goes
   * back where it was (the menu's button) while the menu is still in the page: Svelte takes the menu away before its
   * cleanup runs, so a focus given back there came too late and stayed on the page's body. */
  function closeWhole() {
    if (el?.contains(document.activeElement) && before instanceof HTMLElement && before.isConnected) before.focus();
    onclose();
  }
  const done = () => (closeAll ?? closeWhole)();
  let el = $state<HTMLDivElement>();
  let active = $state(-1);
  let sub = $state(-1);
  let rows = $state<HTMLElement[]>([]);
  let subTimer: ReturnType<typeof setTimeout> | undefined;

  const entry = (item: MenuItem) => item as MenuEntry;
  const kindOf = (item: MenuItem) => item.kind ?? "item";

  function rectOf(a: MenuAnchor) {
    if (a instanceof HTMLElement) {
      const r = a.getBoundingClientRect();
      return { left: r.left, top: r.top, right: r.right, bottom: r.bottom };
    }
    return { left: a.x, top: a.y, right: a.x, bottom: a.y };
  }

  onMount(() => {
    const m = el!;
    before = document.activeElement;
    showOnTop(m);
    const win = { w: document.documentElement.clientWidth, h: document.documentElement.clientHeight };
    const p = placeMenu(rectOf(anchor), m.offsetWidth, m.offsetHeight, win, side);
    m.style.left = `${p.x}px`;
    m.style.top = `${p.y}px`;
    const closed = popupOpened(m);
    m.focus();
    if (!root) active = items.findIndex(choosable);

    const outside = (e: PointerEvent) => {
      const t = e.target as Element | null;
      if (t?.closest?.(`[data-menu-chain="${chain}"]`)) return;
      if (anchor instanceof HTMLElement && t instanceof Node && anchor.contains(t)) return; // (its button toggles it)
      done();
    };
    if (root) {
      document.addEventListener("pointerdown", outside, true);
      window.addEventListener("blur", done);
      window.addEventListener("resize", done);
    }
    return () => {
      closed();
      clearTimeout(subTimer);
      if (root) {
        document.removeEventListener("pointerdown", outside, true);
        window.removeEventListener("blur", done);
        window.removeEventListener("resize", done);
      }
    };
  });

  function move(step: number, from = active) {
    const n = items.length;
    for (let k = 1; k <= n; k++) {
      const i = (((from + step * k) % n) + n) % n;
      if (choosable(items[i])) {
        active = i;
        rows[i]?.scrollIntoView?.({ block: "nearest" });
        return;
      }
    }
  }

  function openSub(i: number) {
    clearTimeout(subTimer);
    sub = i;
  }

  function activate(i: number) {
    const item = items[i];
    if (!choosable(item)) return;
    if (item.items) {
      openSub(i);
      return;
    }
    if (!item.stays) done();
    item.onclick?.();
  }

  function hover(i: number) {
    if (active !== i) active = choosable(items[i]) ? i : -1;
    clearTimeout(subTimer);
    const item = items[i];
    if (choosable(item) && item.items) subTimer = setTimeout(() => openSub(i), 250);
    else if (sub >= 0) subTimer = setTimeout(() => (sub = -1), 250);
  }

  function keydown(e: KeyboardEvent) {
    switch (e.key) {
      case "ArrowDown":
        move(1);
        break;
      case "ArrowUp":
        move(-1);
        break;
      case "Home":
        move(1, -1);
        break;
      case "End":
        move(-1, items.length);
        break;
      case "Enter":
      case " ":
        if (active >= 0) activate(active);
        break;
      case "ArrowRight": {
        const item = items[active];
        if (active < 0 || !choosable(item) || !item.items) return;
        openSub(active);
        break;
      }
      case "ArrowLeft":
        if (root) return;
        onclose();
        break;
      case "Escape":
        // (a submenu: only it closes, its row's menu takes the focus back)
        if (root) done();
        else onclose();
        break;
      case "Tab":
        done();
        return;
      default:
        return;
    }
    e.preventDefault();
    e.stopPropagation();
  }
</script>

<div
  bind:this={el}
  {id}
  class="menu"
  popover="manual"
  role="menu"
  tabindex="-1"
  aria-label={name}
  aria-activedescendant={active >= 0 ? `${id}-${active}` : undefined}
  data-menu-chain={chain}
  onkeydown={keydown}
>
  {#each items as item, i (i)}
    {#if kindOf(item) === "separator"}
      <div class="msep" role="separator"></div>
    {:else if kindOf(item) === "note"}
      <div class="mi head" role="menuitem" aria-disabled="true" id={`${id}-${i}`}>
        <span class="grow">{entry(item).text}</span>
      </div>
    {:else}
      {@const e = entry(item)}
      <div
        bind:this={rows[i]}
        id={`${id}-${i}`}
        class={[
          "mi",
          i === active && "active",
          e.checked && "selected",
          e.strong && "strong",
          e.danger && "danger",
          e.disabled && "disabled",
        ]}
        role={e.checked !== undefined ? "menuitemcheckbox" : e.dot !== undefined ? "menuitemradio" : "menuitem"}
        aria-checked={e.checked ?? e.dot}
        aria-disabled={e.disabled || undefined}
        aria-haspopup={e.items ? "menu" : undefined}
        aria-expanded={e.items ? sub === i : undefined}
        tabindex="-1"
        use:tip={e.tip}
        onpointermove={() => hover(i)}
        onclick={() => activate(i)}
      >
        <span class="grow">{e.text}</span>
        {#if e.end || e.checked || e.dot || e.items}
          <span class="end">
            {#if e.end}{e.end}{/if}
            {#if e.checked}<Icon name="check" class="tick" />{/if}
            {#if e.dot}<span class="dot"></span>{/if}
            {#if e.items}<Icon name="chevron_right" />{/if}
          </span>
        {/if}
      </div>
      {#if e.items && sub === i && rows[i]}
        <Self
          items={e.items}
          anchor={rows[i]}
          side="right"
          {chain}
          closeAll={done}
          onclose={() => {
            sub = -1;
            el?.focus();
          }}
        />
      {/if}
    {/if}
  {/each}
</div>
