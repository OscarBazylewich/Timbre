<!-- Find a target, Find a measurement (demo J's Find): one search over the files in the app, This PC's and the online
     lists, the tabs and filters with their counts, and the list. Its title bar is Windows' (its X closes it, as Esc
     does); what was done is said in its own last row, with Undo. -->
<script lang="ts">
  import { onMount, tick, untrack } from "svelte";
  import { on } from "../../lib/api/events";
  import type { Choices } from "../../lib/api/types/Choices.gen";
  import { helpOf } from "../../lib/help";
  import { anyPopupOpen, Button, Check, Field, Footer, Segmented, Select, tip } from "../../lib/ui";
  import { boxes } from "../main/boxes.svelte";
  import MessageBox from "../main/MessageBox.svelte";
  import Frame from "../main/settings/Frame.svelte";
  import { hearsTimeLimit } from "../wait/ask";
  import { Finder } from "./find.svelte";
  import List from "./List.svelte";

  /** `shown`: a demo of the Guide's own search, in the page: the window is only looked at then. It asks, saves and hears
   * nothing, and takes no focus. */
  let { shown }: { shown?: Finder } = $props();

  let foot = $state<Footer>();
  let list = $state<List>();
  let search = $state<HTMLInputElement>();
  let cancel = $state<HTMLButtonElement>();

  const toList = () => list?.focus();
  const say = (words: string, ms?: number, undo?: () => void) => foot?.say(words, ms, undo);
  const finder = untrack(() => shown) ?? new Finder(say);
  const answer = $derived(finder.answer);
  const status = $derived(answer?.status ?? "");
  const offline = $derived(status.startsWith("Offline"));

  const TABS = [
    { value: "all", text: "All" },
    { value: "app", text: "In the app" },
    { value: "pc", text: "This PC" },
    { value: "db", text: "Online databases" },
  ] as const;
  const tabs = $derived(TABS.map((t) => ({ ...t, count: answer?.tabs.find((n) => n.tab === t.value)?.count })));

  const itemsOf = (c: Choices | undefined) =>
    (c?.choices ?? []).map(({ value, words }) => ({ value, text: words, tip: words.length > 60 ? words : undefined }));
  const LISTS = [
    { key: "rig", name: "Rig" },
    { key: "form", name: "Type" },
    { key: "site", name: "Source" },
  ] as const;

  onMount(() => {
    if (shown) return;
    boxes.clear();
    finder.onNewView = () => list?.toTop();
    void finder.start();
    search?.focus();
    // (rows are asked for again only when a list moved: This PC's search tells its count many times a second)
    let [lists, library] = ["", ""];
    const offs = [
      on("lists", ({ loading, count, changes }) => {
        const now = JSON.stringify([loading, count, changes]);
        if (now !== lists) void finder.ask();
        lists = now;
      }),
      on("library", ({ scanning, app_changes, changes }) => {
        const now = JSON.stringify([scanning, app_changes, changes]);
        if (now !== library) void finder.ask();
        library = now;
      }),
      on("offline", () => void finder.ask()),
      hearsTimeLimit({ from: "find", say: finder.say }),
    ];
    return () => {
      finder.end();
      for (const off of offs) off();
    };
  });

  async function keydown(e: KeyboardEvent) {
    if (shown || e.defaultPrevented || e.ctrlKey || e.altKey || e.metaKey || anyPopupOpen()) return;
    const at = document.activeElement;
    const inList = at === search || (at instanceof HTMLElement && at.classList.contains("f-list"));
    if (e.key === "Escape") {
      e.preventDefault();
      finder.close();
    } else if (e.key === "Enter" && inList) {
      e.preventDefault();
      if (!e.repeat) await finder.useChosen();
    } else if ((e.key === "ArrowDown" || e.key === "ArrowUp") && inList) {
      e.preventDefault();
      finder.step(e.key === "ArrowDown" ? 1 : -1);
      await tick();
      list?.showChosen();
    }
  }
</script>

<svelte:window onkeydown={keydown} onfocus={() => finder.back()} />

<main class="find">
  <div class="win-body">
    <div class="line">
      <Field
        bind:el={search}
        bind:value={finder.words}
        search
        class="grow"
        placeholder="Search names and databases…"
        data-guide="find-search"
        oninput={() => void finder.ask()}
      />
      <Check
        bind:checked={finder.anyKind}
        text="Targets and measurements"
        data-guide="find-any-kind"
        data-help="#pk-anykind"
        onchange={() => void finder.ask()}
      />
    </div>
    <div class="line between">
      <Segmented
        items={tabs}
        value={finder.tab}
        name="Where to look"
        data-guide="find-tabs"
        data-help="#pk-src"
        onchoose={(tab) => finder.setTab(tab)}
      />
      <span class={["status", offline ? "chip quiet" : "muted"]} role="status" use:tip={status}
        >{offline ? "Offline" : status}</span
      >
    </div>
    <div class="filters">
      <div class="lists">
        {#each LISTS as { key, name } (key)}
          <Select
            items={itemsOf(answer?.[key])}
            value={finder.filters[key]}
            {name}
            data-guide={`find-${name.toLowerCase()}`}
            data-help="pk_filters"
            onchoose={(value) => finder.setFilters({ [key]: value })}
          />
        {/each}
      </div>
      <div class="ticks">
        <Check
          checked={finder.filters.sure}
          text="Known rig"
          tooltip={helpOf("#pk-f-sure")?.line}
          data-guide="find-known-rig"
          data-help="#pk-f-sure"
          onchange={(e) => finder.setFilters({ sure: (e.currentTarget as HTMLInputElement).checked })}
        />
        <Check
          checked={finder.filters.dl}
          text="Available to download"
          data-guide="find-download"
          data-help="#pk-f-dl"
          onchange={(e) => finder.setFilters({ dl: (e.currentTarget as HTMLInputElement).checked })}
        />
        <Button
          kind="quiet"
          disabled={!answer?.clear}
          data-guide="find-clear"
          onclick={() => {
            finder.setFilters({ rig: "", form: "", site: "", sure: false, dl: false });
            // (the button goes off)
            toList();
          }}>Clear filters</Button
        >
      </div>
    </div>
    <List bind:this={list} {finder} />
  </div>
  <Footer bind:this={foot}>
    {#snippet extras()}
      {#if finder.shows("sources")}
        <Button
          icon="list"
          tooltip="Manage local folders and online databases"
          data-guide="find-sources"
          onclick={() => void finder.openSources()}>Sources</Button
        >
      {/if}
      {#if finder.shows("trace")}
        <Button icon="trace" data-guide="find-trace" onclick={() => void finder.traceImage()}>Trace a graph image</Button>
      {/if}
    {/snippet}
  </Footer>
</main>

{#if finder.doomed && !shown}
  {@const doomed = finder.doomed}
  {@const shut = () => (finder.doomed = null)}
  <Frame
    title="Delete"
    guide="find-delete"
    describedby="find-delete-words"
    main={() => cancel}
    onclose={shut}
    beside={toList}
  >
    <p id="find-delete-words" class="question">
      Delete “{doomed.label}” ({doomed.names.length} file{doomed.names.length === 1 ? "" : "s"}) from AutoEQ Studio? Original
      files in other folders won't be affected.
    </p>
    {#snippet foot()}
      <Button kind="danger" data-guide="find-delete-yes" onclick={() => void finder.remove(doomed)}>Delete</Button>
      <Button bind:el={cancel} kind="accent" data-guide="find-delete-cancel" onclick={shut}>Cancel</Button>
    {/snippet}
  </Frame>
{/if}
{#if boxes.shown && !shown}
  {#key boxes.shown}
    <MessageBox title={boxes.shown.title} words={boxes.shown.words} onok={() => boxes.closed()} beside={toList} />
  {/key}
{/if}

<style>
  .find {
    display: flex;
    flex-direction: column;
    height: 100%;
  }
  .win-body {
    padding: 12px 18px;
  }
  .line,
  .lists,
  .ticks {
    display: flex;
    align-items: center;
    gap: 10px;
    min-width: 0;
  }
  .line.between {
    justify-content: space-between;
  }
  .line > :global(*) {
    flex: none;
  }
  .line > :global(.grow) {
    flex: 1;
  }
  .line > .status {
    flex: 0 1 auto;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .status:empty {
    visibility: hidden;
  }
  /* (narrower than the window goes: the Guide's frame) */
  @media (max-width: 640px) {
    .line.between {
      flex-wrap: wrap;
    }
    .line > .status {
      flex: none;
    }
    .status:empty {
      display: none;
    }
  }
  /* (one line where there is room for both, else the ticks under the lists) */
  .filters {
    display: flex;
    flex-wrap: wrap;
    gap: 8px 10px;
  }
  .lists {
    flex: 1 1 440px;
  }
  .lists > :global(.combo) {
    flex: 1 1 0;
    max-width: 220px;
  }
  /* ("Made for all types", the longest of the lists' own words, whole at the width the window opens at) */
  .lists > :global(.combo:nth-child(2)) {
    flex-grow: 1.25;
  }
  .question {
    overflow-wrap: anywhere;
  }
  /* (the line has little room at the window's smallest: its words go on to more lines, never cut) */
  .find :global(.message-line .words) {
    white-space: normal;
  }
  .find :global(.message-line .undo.gone) {
    display: none;
  }
</style>
