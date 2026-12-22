<!-- History (demo J): the EQs that you saved or copied, or every run's, by day and the newest first. A row's Show puts
     its EQ back in Make an EQ; its ⋯ copies it, keeps it to compare or takes it out. Its title bar is Windows' (its X
     closes it, as Esc does); what was done is said in its own last row, with Undo. -->
<script lang="ts">
  import { onMount, tick, untrack } from "svelte";
  import { guideName } from "../../lib/api/conventions";
  import { helpOf } from "../../lib/help";
  import { anyPopupOpen, Button, Check, EmptyText, enterPresses, Field, Footer, Menu, Select } from "../../lib/ui";
  import type { HistoryEntry } from "../eq/layout/history";
  import { boxes } from "../main/boxes.svelte";
  import MessageBox from "../main/MessageBox.svelte";
  import Frame from "../main/settings/Frame.svelte";
  import { History, KEEPS } from "./history.svelte";
  import * as rows from "./rows";

  /** `shown`: what a demo of the Guide shows of it, in the page: the window is only looked at then. It reads, saves and
   * hears nothing, and takes no focus. */
  let { shown }: { shown?: History } = $props();

  let foot = $state<Footer>();
  let list = $state<HTMLElement>();
  let search = $state<HTMLInputElement>();
  let cancel = $state<HTMLButtonElement>();
  let menu = $state.raw<{ at: HTMLElement; entry: HistoryEntry } | null>(null);

  const history = untrack(() => shown) ?? new History((words, ms, undo) => foot?.say(words, ms, undo));
  const count = $derived(history.entries.length);
  const first = $derived(history.shown[0]);

  onMount(() => {
    if (shown) return;
    boxes.clear();
    void history.start();
    search?.focus();
    return () => history.end();
  });

  const toSearch = () => search?.focus();
  const mores = () => [...(list?.querySelectorAll<HTMLElement>("[data-guide^='history-more:']") ?? [])];

  /** The list for what is asked now, from its top. */
  function searched(): void {
    history.searched();
    if (list) list.scrollTop = 0;
  }

  /** The row goes with its ⋯, which had the focus: the ⋯ now in its place takes it. */
  async function remove(entry: HistoryEntry, at: HTMLElement): Promise<void> {
    const place = mores().indexOf(at);
    await history.remove(entry);
    await tick();
    if (document.activeElement !== document.body || boxes.shown) return;
    const now = mores();
    (now[Math.min(place, now.length - 1)] ?? search)?.focus();
  }

  function moreName(e: HistoryEntry): string {
    return `More actions for ${rows.nameOf(e)}, ${rows.dayOfEntry(e)} ${rows.timeOf(e)}`;
  }

  /** (the menu shuts, and its row's entry goes from `menu`, before what was chosen runs) */
  function actions(entry: HistoryEntry, at: HTMLElement) {
    return [
      { text: "Copy", onclick: () => void history.copy(entry) },
      ...(history.features.includes("compare")
        ? [{ text: "Keep to compare", onclick: () => void history.keepToCompare(entry, at) }]
        : []),
      { kind: "separator" as const },
      { text: "Remove from History", onclick: () => void remove(entry, at) },
    ];
  }

  function keydown(e: KeyboardEvent) {
    if (shown || e.key !== "Escape" || e.defaultPrevented || anyPopupOpen()) return;
    e.preventDefault();
    void history.close();
  }
</script>

<svelte:window onkeydown={keydown} />

<main
  class="history"
  use:enterPresses={() => list?.querySelector<HTMLElement>("[data-guide^='history-show:']")}
>
  <div class="win-body">
    <div class="line">
      <Field
        bind:el={search}
        bind:value={history.typed}
        search
        class="grow"
        placeholder="Search measurements, targets and methods…"
        data-guide="history-search"
        oninput={searched}
      />
      {#if history.device !== null}
        <Check
          bind:checked={history.only}
          text="This measurement only"
          data-guide="history-only"
          data-help="#hist-this"
          onchange={searched}
        />
      {/if}
    </div>
    <div class="line keeps">
      <span class="label" id="history-keeps">History keeps</span>
      <Select
        items={[...KEEPS]}
        value={history.keep}
        name="History keeps"
        data-guide="history-keeps"
        data-help="history.keep"
        onchoose={(keep) => history.setKeep(keep)}
      />
      <Check
        checked={history.before}
        text="Show “Previously EQ'd” below Measurement"
        tooltip={helpOf("history.eqd_before")?.line}
        data-guide="history-before"
        data-help="history.eqd_before"
        onchange={(e) => history.setBefore((e.currentTarget as HTMLInputElement).checked)}
      />
    </div>
    <div class="box has-empty">
      <div
        bind:this={list}
        class="h-list"
        role="list"
        aria-label="Your past EQs"
        data-guide="history-list"
        onscroll={() => (menu = null)}
      >
        {#each history.lines as line (line.id)}
          {#if "heading" in line}
            <h2 class="day">{line.heading}</h2>
          {:else}
            {@const e = line.entry}
            <div class="h-row" role="listitem">
              <div class="words">
                <p class="name">
                  <b>{rows.deviceOf(e)}</b> <span class="ink2">→ {rows.targetOf(e)}</span
                  >{#each rows.marksOf(e) as mark (mark)}{" "}<span class="muted mark">· {mark}</span>{/each}
                </p>
                <p class="about">
                  {#each rows.partsOf(e) as part, i (i)}{#if i}{" "}{/if}<span
                      >{#if i}{"· "}{/if}{part}</span
                    >{/each}
                </p>
              </div>
              <div class="buttons">
                <Button
                  kind={e === first ? "accent" : "plain"}
                  icon="view"
                  tooltip="Load this EQ, with its target and measurement if found"
                  data-guide={guideName("history-show", encodeURIComponent(line.id))}
                  onclick={() => void history.show(e)}>Show</Button
                >
                <Button
                  kind="quiet"
                  icon="more"
                  tooltip="More actions"
                  name={moreName(e)}
                  aria-haspopup="menu"
                  aria-expanded={menu?.entry === e}
                  data-guide={guideName("history-more", encodeURIComponent(line.id))}
                  onclick={(c) =>
                    (menu = menu?.entry === e ? null : { at: c.currentTarget as HTMLElement, entry: e })}
                />
              </div>
            </div>
          {/if}
        {/each}
      </div>
      <EmptyText rows={history.shown.length} text={history.empty} />
    </div>
  </div>
  <Footer bind:this={foot}>
    {#snippet extras()}
      <Button icon="delete" disabled={!count} data-guide="history-clear" onclick={() => (history.asking = true)}
        >Clear history</Button
      >
    {/snippet}
  </Footer>
</main>

{#if menu}
  <Menu
    items={actions(menu.entry, menu.at)}
    anchor={menu.at}
    name={moreName(menu.entry)}
    onclose={() => (menu = null)}
  />
{/if}
{#if history.asking}
  {@const shut = () => (history.asking = false)}
  <Frame
    title="Clear history"
    guide="history-clear-question"
    describedby="history-clear-words"
    main={() => cancel}
    onclose={shut}
    beside={toSearch}
  >
    <p id="history-clear-words">
      Delete {count === 1 ? "the EQ" : `all ${count} EQs`} from History? Saved files remain in your Saved EQs folder.
    </p>
    {#snippet foot()}
      <Button kind="danger" data-guide="history-clear-yes" onclick={() => void history.clear()}>Delete</Button>
      <Button bind:el={cancel} kind="accent" data-guide="history-clear-cancel" onclick={shut}>Cancel</Button>
    {/snippet}
  </Frame>
{/if}
{#if boxes.shown && !shown}
  {#key boxes.shown}
    <MessageBox title={boxes.shown.title} words={boxes.shown.words} onok={() => boxes.closed()} beside={toSearch} />
  {/key}
{/if}

<style>
  .history {
    display: flex;
    flex-direction: column;
    height: 100%;
  }
  .win-body {
    padding: 12px 18px 0;
  }
  .line {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px 12px;
  }
  .line > :global(.grow) {
    flex: 1 1 240px;
  }
  .line :global(input:placeholder-shown) {
    text-overflow: ellipsis;
  }
  .keeps > :global(.combo) {
    flex: 0 1 auto;
    min-width: 0;
  }
  .box {
    flex: 1;
    min-height: 0;
    margin: 0 -8px;
  }
  .h-list {
    height: 100%;
    overflow: hidden auto;
    scrollbar-gutter: stable;
    padding-bottom: 12px;
  }
  .day {
    margin: 0;
    padding: 12px 8px 4px;
    color: var(--muted);
    font-size: 12px;
    font-weight: 500;
    line-height: 18px;
  }
  .day:first-child {
    padding-top: 0;
  }
  /* (its buttons go under its words when these would get less than 240 px beside them) */
  .h-row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px 12px;
    padding: 7px 8px;
    border-radius: 8px;
  }
  .h-row:hover {
    background: var(--subtle);
  }
  .words {
    flex: 1 1 240px;
    min-width: 0;
  }
  .words > p {
    margin: 0;
    overflow-wrap: anywhere;
  }
  .name {
    line-height: 20px;
  }
  .name > b {
    font-weight: 600;
  }
  .mark {
    white-space: nowrap;
  }
  .about {
    color: var(--ink2);
    font-size: 12px;
    line-height: 18px;
  }
  .about > span {
    white-space: nowrap;
  }
  .buttons {
    display: flex;
    flex: none;
    gap: 4px;
  }
  /* (the line has little room at the window's smallest: its words go on to more lines, never cut) */
  .history :global(.message-line .words) {
    white-space: normal;
  }
  .history :global(.message-line .undo.gone) {
    display: none;
  }
</style>
