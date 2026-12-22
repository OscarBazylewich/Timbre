<!-- All results of a run: the grid of the lowest error for each filter count and maximum Q (shaded: it sounds the same as
     the target), over a table of every result (demo J's), sorted by a click on a heading. A click on a result shows it
     in Your result, and the window stays. It opens as wide as its grid needs when the screen has room. Its title bar is
     Windows' (its X closes it, as Esc does). -->
<script lang="ts">
  import { emit } from "@tauri-apps/api/event";
  import { onMount, tick } from "svelte";
  import { call, connected } from "../../lib/api/call";
  import { studioError } from "../../lib/api/errors";
  import { anyPopupOpen, Icon } from "../../lib/ui";
  import { boxes } from "../main/boxes.svelte";
  import MessageBox from "../main/MessageBox.svelte";
  import { cellOf, columnsOf, gridOf, LOWEST_FIRST, MOST_ROWS, sortedBy, tableOf, type Given } from "./results";

  let given = $state.raw<Given | null>(null);
  let shown = $state(-1);
  let sort = $state.raw(LOWEST_FIRST);
  let gridBox = $state<HTMLElement>();

  const grid = $derived(given && gridOf(given));
  const columns = $derived(given ? columnsOf(given) : []);
  const rows = $derived(given ? tableOf(given, sort) : []);

  /** The window as wide as its whole grid needs, once as it opens (commands\compare.rs makes it so). */
  function tellWidth() {
    const table = gridBox?.querySelector("table");
    if (!gridBox || !table || !connected()) return;
    // (the result shown is in bold: each column has room for it)
    table.style.fontWeight = "600";
    const over = table.getBoundingClientRect().width - gridBox.clientWidth;
    table.style.fontWeight = "";
    if (over > 0) emit("results-width", Math.ceil(innerWidth + over)).catch(() => {});
  }

  onMount(() => {
    boxes.clear();
    // (the window shows with its grid measured in its own font: else it grew under your eyes)
    const font = Promise.all([400, 500, 600].map((w) => document.fonts?.load(`${w} 13px Poppins`))).catch(() => {});
    call("win_args").then(
      async (args) => {
        await font;
        given = args as unknown as Given;
        shown = given.shown;
        await tick();
        tellWidth();
      },
      (e: unknown) => boxes.say(studioError(e, "").words, "All results"),
    );
  });

  async function show(id: number) {
    const before = shown;
    shown = id;
    try {
      await call("win_tell", { to: "main", message: { type: "ShowResult", run: given!.run, id } });
    } catch (e) {
      shown = before;
      boxes.say(studioError(e, "").words, "All results");
    }
  }

  function keydown(e: KeyboardEvent) {
    if (e.key !== "Escape" || e.defaultPrevented || anyPopupOpen()) return;
    e.preventDefault();
    call("win_close", {}).catch(() => {});
  }
  // (a click takes the focus nowhere: Enter after it does nothing, as in 1.7.17)
  const still = (e: MouseEvent) => e.preventDefault();
</script>

<svelte:window onkeydown={keydown} />

{#if given}
  <main class="results">
    <div class="win-body">
      <p class="muted">Click a result to show it in Your result</p>
      {#if grid}
        <h2 class="strong">{grid.title}</h2>
        <!-- svelte-ignore a11y_no_static_element_interactions -->
        <div class="grid-box" data-guide="results-grid" bind:this={gridBox} onmousedown={still}>
          <table class="grid" aria-label="Error by filter count and maximum Q">
            <thead>
              <tr>
                <td></td>
                {#each grid.columns as words (words)}<th scope="col">{words}</th>{/each}
              </tr>
            </thead>
            <tbody>
              {#each grid.rows as row, i (i)}
                <tr>
                  <th scope="row">{row.words}</th>
                  {#each row.cells as cell, j (j)}
                    <td>
                      {#if cell}
                        <button
                          type="button"
                          tabindex="-1"
                          class={[cell.same && "same", cell.id === shown && "shown"]}
                          aria-current={cell.id === shown || undefined}
                          onclick={() => void show(cell.id)}>{cell.error}{"  "}<span>({cell.about})</span></button
                        >
                      {:else}<span class="none">–</span>{/if}
                    </td>
                  {/each}
                </tr>
              {/each}
            </tbody>
          </table>
        </div>
      {/if}
      {#if given.results.length > MOST_ROWS}<p class="muted">The {MOST_ROWS} lowest errors are listed</p>{/if}
      <div class="table-box" data-guide="results-table">
        <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
        <table class="table" aria-label="All results" onmousedown={still}>
          <thead>
            <tr>
              {#each columns as c (c.key)}
                {@const by = sort.key === c.key}
                <th
                  scope="col"
                  class={[c.num && "num"]}
                  aria-sort={by ? (sort.down ? "descending" : "ascending") : undefined}
                >
                  {#if c.sorts}
                    <button
                      type="button"
                      class={["head", by && (sort.down ? "down" : "up")]}
                      data-guide={`results-sort:${c.key}`}
                      onclick={() => (sort = sortedBy(sort, c.key))}
                      >{c.title}<Icon name="chevron_down" class="arrow" /></button
                    >
                  {:else}{c.title}{/if}
                </th>
              {/each}
            </tr>
          </thead>
          <tbody>
            {#each rows as r (r.id)}
              <tr class={[r.id === shown && "selected"]} aria-current={r.id === shown || undefined} onclick={() => void show(r.id)}>
                {#each columns as c (c.key)}
                  <td class={[c.num && "num"]}>
                    {#if c.key === "rms"}
                      <button type="button" tabindex="-1"
                        >{cellOf(r, c.key)}{#if r.id === given.pick}{"  "}<span class="pick">✓ recommended</span
                          >{/if}</button
                      >
                    {:else}{cellOf(r, c.key)}{/if}
                  </td>
                {/each}
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
    </div>
  </main>
{/if}
{#if boxes.shown}
  {#key boxes.shown}
    <MessageBox title={boxes.shown.title} words={boxes.shown.words} onok={() => boxes.closed()} />
  {/key}
{/if}

<style>
  .results {
    display: flex;
    flex-direction: column;
    height: 100%;
  }
  .win-body {
    padding: 12px 18px;
  }
  p,
  h2 {
    margin: 0;
  }
  h2 {
    font-size: inherit;
    font-weight: 600;
  }
  button {
    padding: 0;
    border: 0;
    background: none;
    color: inherit;
    font: inherit;
    text-align: left;
    white-space: pre;
    cursor: default;
  }

  /* (never more than 320 px, and less in a low window: the table keeps some rows in sight) */
  .grid-box {
    flex: 0 1 auto;
    min-height: 110px;
    max-height: 320px;
    overflow: auto;
  }
  .grid {
    width: 100%;
    border-collapse: separate;
    border-spacing: 0;
    font-variant-numeric: tabular-nums;
  }
  .grid th {
    height: 32px;
    padding: 0 8px;
    background: var(--bg);
    color: var(--muted);
    font-size: 11.5px;
    font-weight: 500;
    text-align: left;
    white-space: nowrap;
  }
  .grid thead th,
  .grid thead td {
    position: sticky;
    top: 0;
    z-index: 1;
    border-bottom: 1px solid var(--line);
    background: var(--bg);
  }
  .grid tbody th {
    position: sticky;
    left: 0;
    color: var(--ink2);
  }
  .grid thead td {
    left: 0;
    z-index: 2;
  }
  .grid tbody > tr > * {
    border-bottom: 1px solid var(--line);
  }
  .grid tbody td {
    padding: 2px;
  }
  .grid td > button,
  .grid td > .none {
    display: block;
    width: 100%;
    padding: 5px 6px;
    border-radius: var(--radius-row);
  }
  .grid td > button > span,
  .none {
    color: var(--ink2);
  }
  .grid td > button:hover {
    background: var(--subtle);
  }
  .grid .same {
    background: var(--pill);
  }
  .grid .same:hover {
    background: color-mix(in oklab, var(--pill) 92%, var(--ink));
  }
  .grid .shown {
    font-weight: 600;
    box-shadow: inset 0 0 0 1.5px var(--accent);
  }

  /* (its heading and three rows at the least) */
  .table-box {
    flex: 1 1 160px;
    min-height: 146px;
    overflow: auto;
  }
  .table {
    font-variant-numeric: tabular-nums;
  }
  .table th {
    position: sticky;
    top: 0;
    z-index: 1;
    background: var(--bg);
  }
  .table td {
    height: 38px;
  }
  .head :global(.arrow) {
    width: 10px;
    height: 10px;
    margin-left: 4px;
    visibility: hidden;
  }
  /* (a number's column: its heading ends where its numbers do) */
  .num > .head {
    display: inline-flex;
    flex-direction: row-reverse;
    align-items: center;
  }
  .num > .head :global(.arrow) {
    margin: 0 4px 0 0;
  }
  .head:hover {
    color: var(--ink);
  }
  .head.up :global(.arrow) {
    visibility: visible;
    transform: rotate(180deg);
  }
  .head.down :global(.arrow) {
    visibility: visible;
  }
  .pick {
    color: var(--good);
  }
  @media (forced-colors: active) {
    .grid .same {
      forced-color-adjust: none;
      color: HighlightText;
      background: Highlight;
    }
    .grid .same > span,
    .table .selected .pick {
      color: HighlightText;
    }
    .grid .shown {
      outline: 2px solid CanvasText;
      outline-offset: -2px;
    }
  }
</style>
