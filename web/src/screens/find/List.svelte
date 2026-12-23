<!-- Find's list (demo J's rows): the headings, the rows, a measurement's files under it, and the notes, each as Rust
     words them. Only the lines in sight are in the page (lines.ts). -->
<script lang="ts">
  import { onMount, untrack } from "svelte";
  import { guideName } from "../../lib/api/conventions";
  import type { FileRow } from "../../lib/api/types/FileRow.gen";
  import type { FoundRow } from "../../lib/api/types/FoundRow.gen";
  import { Button, Check, EmptyText, Icon, Menu, tip, type MenuItem } from "../../lib/ui";
  import { usable } from "../../lib/ui/focus-back";
  import type { Finder } from "./find.svelte";
  import { drawnLines, idOf, Parts, topsOf } from "./lines";

  let { finder }: { finder: Finder } = $props();
  const SLOW_MS = 300;
  /** How Rust's words begin for This PC with nothing in it, its search over (rust\find\src\answer.rs). */
  const NOTHING_NEW = "No new ";
  let el = $state<HTMLDivElement>();
  let top = $state(0);
  // (no height until the page is laid out: a list's usual one)
  let height = $state(0);
  /** The line that has the focus, by its id. */
  let focused = $state("");
  let menu = $state.raw<{ at: HTMLElement; name: string; items: MenuItem[] } | null>(null);

  const lines = $derived(finder.lines);
  const tops = $derived(topsOf(lines));
  const kept = $derived(focused ? lines.findIndex((l, i) => idOf(l, i) === focused) : -1);
  const parts = new Parts();
  const drawn = $derived(parts.take(lines, drawnLines(tops, top, height || 600, kept)));
  /** The first answer takes a while (Rust makes the online rows once): said only then, so it doesn't flash. */
  let slow = $state(false);
  onMount(() => {
    const timer = setTimeout(() => (slow = true), SLOW_MS);
    return () => clearTimeout(timer);
  });
  /** One note and nothing else: the list's empty words, in its middle. */
  const empty = $derived.by(() => {
    if (lines.length === 1 && lines[0].line === "note") {
      const { words } = lines[0];
      return words.startsWith(NOTHING_NEW) && finder.shows("sources") ? `${words}. Click Sources to add a folder.` : words;
    }
    return finder.failed || (slow && !finder.answer ? "Loading…" : "");
  });

  $effect(() => {
    if (!el || typeof ResizeObserver === "undefined") return;
    const list = el;
    const watch = new ResizeObserver(() => (height = list.clientHeight));
    watch.observe(list);
    return () => watch.disconnect();
  });

  /** The control in a line that has the focus, as the list is about to be drawn again. */
  let held: { control: HTMLElement; id: string; i: number } | null = null;
  const redrawn = () => void [drawn, finder.busy];

  $effect.pre(() => {
    redrawn();
    const control = document.activeElement;
    const i = control instanceof HTMLElement && el?.contains(control) ? lineOf(control) : -1;
    // (a control that leaves the page tells it, which draws the list once more before the next step: what is held stays)
    if (i >= 0) held = { control: control as HTMLElement, id: untrack(() => focused), i };
  });
  // Drawn: a control that went (its file moved or deleted, its Use off while one downloads) gives the focus to the list,
  // where ↑ ↓ go on from the same place. (its part of the page can draw another file's line by now: Enter there would
  // open that file's menu)
  $effect(() => {
    redrawn();
    if (!held) return;
    const { control, id, i } = held;
    held = null;
    untrack(() => {
      const now = lineOf(control);
      if (usable(control) && lines[now] && idOf(lines[now], now) === id) return;
      const rowsAbove = lines.slice(0, i).filter((l) => l.line === "row").length;
      finder.goOnFrom(id, id.startsWith("file:") ? rowsAbove - 1 : rowsAbove);
      focus();
    });
  });

  export function focus(): void {
    el?.focus({ preventScroll: true });
  }

  /** The list from its top (another search). */
  export function toTop(): void {
    if (el) el.scrollTop = 0;
    top = 0;
  }

  /** The chosen row in sight. */
  export function showChosen(): void {
    const i = lines.findIndex((l) => l.line === "row" && l.row.key === finder.chosen);
    if (!el || i < 0) return;
    // (the first row with its heading)
    const from = i === 1 ? 0 : tops[i];
    if (from < el.scrollTop) el.scrollTop = from;
    else if (tops[i + 1] > el.scrollTop + el.clientHeight) el.scrollTop = tops[i + 1] - el.clientHeight;
  }

  const guide = (name: string, key: string) => guideName(name, encodeURIComponent(key));
  const lineOf = (at: EventTarget | null) => Number((at as HTMLElement).closest<HTMLElement>("[data-line]")?.dataset.line ?? -1);
  const onControl = (e: Event) => !!(e.target as HTMLElement).closest("button, label, input");

  function rowMenu(row: FoundRow, at: HTMLElement): void {
    const label = row.files_shown === null ? row.names[0] : row.name;
    const kind = row.files_shown === null ? "target" : "measurement";
    const first =
      row.files_shown === null
        ? { text: "Move to Measurement", onclick: () => void finder.move("target", row.names[0]) }
        : { text: row.files_shown ? "Hide files" : "Show files", onclick: () => finder.toggleFiles(row.name) };
    openMenu(at, row.more ?? "", [first, ...remove(() => (finder.doomed = { kind, names: row.names, label }))]);
  }

  function fileMenu(file: FileRow, at: HTMLElement): void {
    const { name } = file;
    openMenu(at, file.more, [
      { text: "Move to Target", onclick: () => void finder.move("measurement", name) },
      ...remove(() => (finder.doomed = { kind: "measurement", names: [name], label: name })),
    ]);
  }

  const remove = (onclick: () => void): MenuItem[] => [{ kind: "separator" }, { text: "Delete", danger: true, onclick }];

  function openMenu(at: HTMLElement, name: string, items: MenuItem[]): void {
    menu = menu?.at === at ? null : { at, name, items };
  }

  function choose(e: MouseEvent): void {
    const line = lines[lineOf(e.target)];
    if (line?.line === "row" && !onControl(e)) finder.choose(line.row.key);
  }

  function twice(e: MouseEvent): void {
    const line = lines[lineOf(e.target)];
    if (line?.line === "row" && !onControl(e)) void finder.use(line.row);
  }
</script>

{#snippet more(name: string, key: string, open: (at: HTMLElement) => void)}
  <Button
    kind="quiet"
    icon="more"
    tooltip="More actions"
    {name}
    aria-haspopup="menu"
    aria-expanded={menu?.name === name}
    data-guide={guide("find-more", key)}
    onclick={(e) => open(e.currentTarget as HTMLElement)}
  />
{/snippet}

<div class="box has-empty">
  <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions,
       a11y_click_events_have_key_events (its keys, ↑ ↓ and Enter, are the window's: Window.svelte) -->
  <div
    bind:this={el}
    class="f-list"
    role="list"
    aria-label="Results"
    tabindex="0"
    data-guide="find-list"
    onscroll={() => {
      top = el?.scrollTop ?? 0;
      menu = null;
    }}
    onfocusin={(e) => {
      const i = lineOf(e.target);
      focused = i < 0 ? "" : idOf(lines[i], i);
    }}
    onfocusout={() => (focused = "")}
    onclick={choose}
    ondblclick={twice}
  >
    {#if !empty}
      <div class="whole" style:height={`${tops[lines.length]}px`} role="presentation"></div>
      {#each drawn as { i, part } (part)}
        {@const line = lines[i]}
        <div class="line" style:transform={`translateY(${tops[i]}px)`} data-line={i} role="presentation">
          {#if line.line === "row"}
            {@const row = line.row}
            {@const trace = row.mark?.mark === "trace" ? row.mark : null}
            <div
              class={["f-row", row.key === finder.chosen && "selected"]}
              role="listitem"
              aria-current={row.key === finder.chosen || undefined}
              aria-setsize={lines.length}
              aria-posinset={i + 1}
            >
              <div class="f-name">
                <b use:tip={row.name}>{row.title}</b>
                <span class="sub" use:tip={row.sub_tip}>{row.sub}</span>
              </div>
              <span class="muted small" use:tip={row.other?.tip}>{row.other?.words ?? ""}</span>
              <span class="tagged"><span class="chip" use:tip={row.tag.tip}>{row.tag.words}</span></span>
              <span class="f-cell">
                {#if row.mark?.mark === "download"}
                  <span class="muted mark" role="img" aria-label={row.mark.tip} use:tip={row.mark.tip}
                    ><Icon name="download" /></span
                  >
                {/if}
              </span>
              <span class="f-cell">
                {#if row.preview}
                  {@const hide = row.preview.words === "Hide"}
                  <Button
                    icon={hide ? "hide" : "view"}
                    name={row.preview.words}
                    tooltip={row.preview.tip || row.preview.words}
                    data-guide={guide("find-preview", row.key)}
                    onclick={(e) => void finder.preview(row, e.currentTarget as HTMLElement)}
                  />
                {/if}
              </span>
              <Button
                kind={row === finder.main ? "accent" : "plain"}
                class="f-use"
                disabled={!row.use_on || finder.busy !== null}
                tooltip={trace?.tip}
                data-guide={guide("find-use", row.key)}
                onclick={(e) => void finder.use(row, e.currentTarget as HTMLElement)}>{trace ? "Trace" : "Use"}</Button
              >
              <span class="f-cell">
                {#if row.more}{@render more(row.more, row.key, (at) => rowMenu(row, at))}{/if}
              </span>
            </div>
          {:else if line.line === "file"}
            {@const file = line.file}
            <div class="f-file" role="listitem">
              <Check
                checked={file.included}
                text={file.name}
                tooltip={file.tip}
                data-guide={guide("find-file", file.name)}
                onchange={(e) => void finder.tick(file, (e.currentTarget as HTMLInputElement).checked)}
              />
              {@render more(file.more, file.name, (at) => fileMenu(file, at))}
            </div>
          {:else}
            <div class={line.line === "heading" ? "f-head" : "f-note"} role="listitem">{line.words}</div>
          {/if}
        </div>
      {/each}
    {/if}
  </div>
  <EmptyText rows={empty ? 0 : 1} text={empty} />
</div>
{#if menu}<Menu items={menu.items} anchor={menu.at} name={menu.name} onclose={() => (menu = null)} />{/if}

<style>
  .box {
    flex: 1;
    min-height: 0;
    /* (the chosen row's fill goes past its words, as demo J has it) */
    margin: 0 -8px;
  }
  .f-list {
    position: relative;
    height: 100%;
    overflow: hidden auto;
    /* (a redraw keeps the place itself: Edge moving it as lines come and go would jump) */
    overflow-anchor: none;
  }
  .line {
    position: absolute;
    inset: 0 0 auto;
  }
  .f-row {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto 64px 26px 32px 72px 32px;
    column-gap: 8px;
    align-items: center;
    height: 50px;
    padding: 0 8px;
    border-radius: 8px;
  }
  .f-row:hover {
    background: var(--subtle);
  }
  .f-row.selected {
    background: var(--tint);
  }
  .f-name {
    min-width: 0;
  }
  .f-name > * {
    display: block;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .f-name > b {
    font-weight: 500;
    line-height: 20px;
  }
  .f-name > .sub {
    font-size: 12px;
    line-height: 18px;
    color: var(--ink2);
  }
  .tagged {
    display: grid;
    justify-items: center;
    min-width: 0;
  }
  .tagged > .chip {
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .f-cell {
    display: grid;
    place-items: center;
  }
  .mark {
    display: grid;
  }
  .f-row :global(.f-use) {
    padding: 0;
  }
  .f-file {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    height: 34px;
    padding: 0 8px 0 28px;
  }
  .f-head,
  .f-note {
    padding: 0 8px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    color: var(--muted);
  }
  .f-head {
    height: 32px;
    padding-top: 10px;
    font-size: 12px;
  }
  .f-note {
    height: 34px;
    line-height: 34px;
  }
  @media (forced-colors: active) {
    /* (pointed at: the engine draws a fill as the window's own colour, so nothing showed) */
    .f-row:not(.selected):hover {
      background: none;
    }
    .f-row:not(.selected):hover::before {
      content: "";
      position: absolute;
      inset: 0;
      z-index: -1;
      forced-color-adjust: none;
      border-radius: 8px;
      background: color-mix(in srgb, CanvasText 5%, transparent);
    }
    /* (else the engine lays the window's colour behind the words, as boxes in the fill) */
    .f-row:not(.selected):hover > .f-name,
    .f-row:not(.selected):hover .sub {
      forced-color-adjust: none;
      color: CanvasText;
    }
    .f-row.selected {
      forced-color-adjust: none;
      color: HighlightText;
      background: Highlight;
    }
    .f-row.selected .sub,
    .f-row.selected .muted,
    .f-row.selected :global(.btn.icon-only) {
      color: HighlightText;
    }
    .f-row.selected :global(.btn) {
      border-color: HighlightText;
    }
  }
</style>
