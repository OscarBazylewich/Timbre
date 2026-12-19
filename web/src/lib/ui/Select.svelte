<!-- A drop-down list (search_combo.py's SearchCombo). The chosen choice shows whole, or ends in "…" when the box is
     narrower; nothing chosen shows the gray placeholder. Its list opens as wide as its longest choice; past
     SEARCH_FROM choices it opens with a search box ("Search…"): only rows with every word typed stay, "No results" when
     none; ↑ ↓ Page Up/Down move, Enter chooses, Esc closes; at most 520 px wide and 14 rows, below the box or above it
     when there is more room there, and as high while it is searched as it opened. ↑ ↓ on the closed box choose the
     next or the one before, as Windows' own; Space, F4 or Alt+↓ open it; Enter is the window's (its accent button),
     as Qt's drop-down leaves it. sort: A to Z, numbers as numbers, the first `pinned` choices kept on top. -->
<script lang="ts" generics="V">
  import { tick } from "svelte";
  import Icon from "./Icon.svelte";
  import { SEARCH_FROM, matches, placeList, sortItems, type SelectItem } from "./select";
  import { newId } from "./dom";
  import { popupOpened, showOnTop } from "./popups";
  import { tip } from "./tooltip";
  import type { DataAttributes } from "./attrs";

  interface Props extends DataAttributes {
    items: SelectItem<V>[];
    value?: V | null;
    placeholder?: string;
    name?: string;
    width?: number;
    disabled?: boolean;
    tooltip?: string;
    sort?: boolean;
    pinned?: number;
    /** a choice the person made (in the list, or with ↑ ↓) */
    onchoose?: (value: V) => void;
    el?: HTMLElement;
  }
  let {
    items,
    value = $bindable(null),
    placeholder = "",
    name,
    width,
    disabled = false,
    tooltip,
    sort = false,
    pinned = 0,
    onchoose,
    el = $bindable(),
    ...data
  }: Props = $props();

  const id = newId("select");
  const list = $derived(sort ? sortItems(items, pinned) : items);
  const chosen = $derived(list.findIndex((it) => it.value === value));
  const long = $derived(list.length > SEARCH_FROM);
  let open = $state(false);
  let typed = $state("");
  let active = $state(-1);
  // (the marked row is filled only once the keys, the pointer or a search moved it: as the list opens, the chosen
  // row shows only in the accent's words with its tick, as demo J's open list)
  let marking = $state(false);
  let listEl = $state<HTMLDivElement>();
  let searchEl = $state<HTMLInputElement>();
  let rowsEl = $state<HTMLDivElement>();
  let rowEls = $state<HTMLElement[]>([]);
  const shown = $derived(list.map((_, i) => i).filter((i) => !long || matches(list[i].text, typed)));

  /** Is the box showing its placeholder (nothing chosen)? */
  export function showsPlaceholder(): boolean {
    return chosen < 0 && placeholder !== "";
  }

  async function openList() {
    if (disabled || open) return;
    typed = "";
    active = chosen;
    marking = false;
    open = true;
    await tick();
    place();
    (long ? searchEl : rowsEl)?.focus();
    scrollToActive();
  }

  function close(refocus = true) {
    if (!open) return;
    open = false;
    if (refocus) el?.focus();
  }

  function choose(i: number) {
    const item = list[i];
    if (!item) return;
    close();
    value = item.value;
    onchoose?.(item.value);
  }

  function place() {
    if (!listEl || !el) return;
    const r = el.getBoundingClientRect();
    listEl.style.minWidth = `${r.width}px`;
    listEl.style.maxHeight = "";
    listEl.style.height = "";
    showOnTop(listEl);
    const want = listEl.offsetHeight;
    const room = { left: 0, top: 0, width: document.documentElement.clientWidth, height: document.documentElement.clientHeight };
    const p = placeList(r.top, r.height, r.left, listEl.offsetWidth, want, room);
    listEl.style.left = `${p.x}px`;
    listEl.style.top = `${p.y}px`;
    // (the long list keeps the height it opened with while its search hides rows, as search_combo.py's fixed size:
    // opened above its box, a shorter list would leave its box, its top staying where it was)
    if (long) listEl.style.height = `${p.h}px`;
    else if (p.h < want) listEl.style.maxHeight = `${p.h}px`;
  }

  function scrollToActive() {
    if (active >= 0) rowEls[active]?.scrollIntoView?.({ block: "nearest" });
  }

  /** After typing in the search box: the marked row stays if it still shows; else the first that shows, except
   * with nothing typed and nothing chosen, when no row is marked. */
  function refilter() {
    const rows = shown;
    if ((active < 0 || !rows.includes(active)) && (typed.trim() !== "" || chosen >= 0)) active = rows[0] ?? -1;
    marking = typed.trim() !== "";
    scrollToActive();
  }

  // (open: a press elsewhere, the window losing the focus or changing size closes it)
  $effect(() => {
    if (!open || !listEl) return;
    const pop = listEl;
    const closed = popupOpened(pop);
    const outside = (e: PointerEvent) => {
      const t = e.target as Node | null;
      if (!pop.contains(t) && !el?.contains(t)) close(false);
    };
    const away = () => close(false);
    document.addEventListener("pointerdown", outside, true);
    window.addEventListener("blur", away);
    window.addEventListener("resize", away);
    return () => {
      closed();
      document.removeEventListener("pointerdown", outside, true);
      window.removeEventListener("blur", away);
      window.removeEventListener("resize", away);
    };
  });

  function moveBy(step: number) {
    const rows = shown;
    if (!rows.length) return;
    const n = rows.indexOf(active);
    active = rows[Math.max(0, Math.min(rows.length - 1, n + step))];
    marking = true;
    scrollToActive();
  }

  function listKey(e: KeyboardEvent) {
    switch (e.key) {
      case "ArrowDown":
        moveBy(1);
        break;
      case "ArrowUp":
        moveBy(-1);
        break;
      case "PageDown":
        moveBy(10);
        break;
      case "PageUp":
        moveBy(-10);
        break;
      case "Home":
        if (long) return;
        moveBy(-list.length);
        break;
      case "End":
        if (long) return;
        moveBy(list.length);
        break;
      case "Enter":
        if (active >= 0 && shown.includes(active)) choose(active);
        break;
      case "Escape":
        close();
        break;
      case "Tab":
        close(false);
        return;
      default:
        return;
    }
    e.preventDefault();
    e.stopPropagation();
  }

  function boxKey(e: KeyboardEvent) {
    if (disabled) return;
    const step = e.key === "ArrowDown" ? 1 : e.key === "ArrowUp" ? -1 : 0;
    if (e.key === " " || e.key === "F4" || (e.altKey && step)) {
      void openList();
    } else if (step) {
      const next = chosen < 0 ? (step > 0 ? 0 : -1) : chosen + step;
      if (next < 0 || next >= list.length) return;
      value = list[next].value;
      onchoose?.(list[next].value);
    } else {
      return;
    }
    e.preventDefault();
  }
</script>

<div
  bind:this={el}
  class={["combo", chosen < 0 && placeholder !== "" && "placeholder", open && "open"]}
  role="combobox"
  tabindex={disabled ? -1 : 0}
  aria-expanded={open}
  aria-haspopup="listbox"
  aria-controls={`${id}-rows`}
  aria-label={name}
  aria-disabled={disabled || undefined}
  style:width={width ? `${width}px` : undefined}
  use:tip={tooltip}
  {...data}
  onclick={() => (open ? close() : openList())}
  onkeydown={boxKey}
>
  <!-- (every choice laid in one place, only the chosen one seen: at its own size the box is as wide as its widest
       choice, so each shows whole, and narrower each ends in "…") -->
  <span class="texts">
    {#each list as item, i (i)}
      <span class={["t", i === chosen && "shown"]} aria-hidden={i === chosen ? undefined : "true"}>{item.text}</span>
    {/each}
    {#if placeholder}
      <span class={["t", chosen < 0 && "shown"]} aria-hidden={chosen < 0 ? undefined : "true"}>{placeholder}</span>
    {/if}
  </span>
</div>
{#if open}
  <div bind:this={listEl} class={["menu", "select-list", long && "long"]} popover="manual" data-list={id}>
    {#if long}
      <span class="textbox search">
        <Icon name="find" />
        <input
          bind:this={searchEl}
          bind:value={typed}
          type="text"
          placeholder="Search…"
          aria-label={`Search ${name || "the list"}`}
          role="combobox"
          aria-expanded="true"
          aria-controls={`${id}-rows`}
          aria-activedescendant={active >= 0 ? `${id}-${active}` : undefined}
          spellcheck="false"
          oninput={refilter}
          onkeydown={listKey}
        />
        {#if typed}
          <button
            type="button"
            class="clear"
            aria-label="Clear"
            tabindex="-1"
            onclick={() => {
              typed = "";
              refilter();
              searchEl?.focus();
            }}><Icon name="close" /></button
          >
        {/if}
      </span>
    {/if}
    <div
      bind:this={rowsEl}
      class="rows"
      id={`${id}-rows`}
      role="listbox"
      aria-label={name || "Items"}
      tabindex={long ? undefined : -1}
      aria-activedescendant={!long && active >= 0 ? `${id}-${active}` : undefined}
      onkeydown={long ? undefined : listKey}
    >
      {#each shown as i (i)}
        <!-- svelte-ignore a11y_click_events_have_key_events (the keys are the list's: it marks a row by
             aria-activedescendant, as the search box does) -->
        <div
          bind:this={rowEls[i]}
          id={`${id}-${i}`}
          class={["mi", i === active && marking && "active", i === chosen && "selected"]}
          role="option"
          aria-selected={i === chosen}
          tabindex="-1"
          use:tip={list[i].tip}
          onpointermove={() => {
            active = i;
            marking = true;
          }}
          onclick={() => choose(i)}
        >
          <span class="grow">{list[i].text}</span>
          {#if i === chosen}<span class="end"><Icon name="check" class="tick" /></span>{/if}
        </div>
      {/each}
      {#if long && shown.length === 0}
        <div class="mi none" role="presentation">No results</div>
      {/if}
    </div>
  </div>
{/if}

<style>
  .texts {
    display: grid;
    min-width: 0;
  }
  .t {
    grid-area: 1 / 1;
    visibility: hidden;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .t.shown {
    visibility: visible;
  }
  .select-list {
    display: flex;
    flex-direction: column;
    gap: 4px;
    width: max-content;
    max-width: calc(100vw - 8px);
  }
  .select-list.long {
    max-width: 520px;
  }
  .select-list.long .rows {
    max-height: calc(14 * 32px);
  }
  .rows {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    outline: none;
  }
  .search {
    flex: none;
  }
</style>
