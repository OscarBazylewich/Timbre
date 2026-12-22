<!-- Sources (demo J's): the folders of This PC that Find searches, and the online databases. Every change is saved at
     once and can be undone in the window's last row. Its title bar is Windows'; Esc closes it too. -->
<script lang="ts">
  import { open } from "@tauri-apps/plugin-dialog";
  import { onMount } from "svelte";
  import { guideName } from "../../lib/api/conventions";
  import { studioError } from "../../lib/api/errors";
  import { on } from "../../lib/api/events";
  import { anyPopupOpen, Button, Field, Footer, Segmented, tip, type TabItem } from "../../lib/ui";
  import { focusBack } from "../find/focus.svelte";
  import AddDatabase from "./AddDatabase.svelte";
  import Databases from "./Databases.svelte";
  import { Sources, type Show } from "./sources.svelte";

  let foot = $state<Footer>();
  let addFolder = $state<HTMLButtonElement>();
  let folderList = $state<HTMLElement>();
  let table = $state<Databases>();
  let adding = $state(false);

  const toTable = () => table?.focus();
  // (Undo goes as it is pressed: the table takes its focus)
  const say = (words: string, ms?: number, undo?: () => void) =>
    foot?.say(words, ms, undo && (() => (toTable(), undo())));
  const sources = new Sources(say);
  const view = $derived(sources.view);
  const SHOWS: TabItem<Show>[] = [
    { value: "all", text: "All" },
    { value: "on", text: "On" },
    { value: "off", text: "Off" },
  ];

  focusBack(() => adding, toTable);

  onMount(() => {
    sources.start();
    const offs = [
      on("lists", () => void sources.draw()),
      on("library", () => void sources.draw()),
      on("offline", ({ offline }) => (sources.offline = offline)),
    ];
    return () => {
      sources.end();
      for (const off of offs) off();
    };
  });

  async function chooseFolder() {
    try {
      const folder = await open({ directory: true, title: "Add a folder", defaultPath: view?.folder_start });
      if (folder) await sources.addFolder(folder, addFolder);
    } catch (e) {
      say(studioError(e, "").words);
    }
  }

  function removeFolder(path: string) {
    sources.removeFolder(path);
    // (its button goes with the row)
    folderList?.focus({ preventScroll: true });
  }

  function keydown(e: KeyboardEvent) {
    if (e.key !== "Escape" || e.defaultPrevented || anyPopupOpen()) return;
    e.preventDefault();
    void sources.close();
  }
</script>

<svelte:window onkeydown={keydown} />

<main class="sources">
  <div class="win-body">
    <section class="folders" data-help="library.folders">
      <h2 class="w-head">Folders to search</h2>
      <div class="folder-list" bind:this={folderList} role="list" aria-label="Folders to search" tabindex="-1">
        <!-- (old settings can list a folder twice) -->
        {#each view?.folders ?? [] as folder, i (i)}
          <div class="folder" role="listitem">
            <span class="path" use:tip={folder.path}>{folder.path}</span>
            <span class="ink2 num" use:tip={"Curves found"}>{folder.curves.toLocaleString("en-US")}</span>
            <Button
              icon="close"
              name={`Remove ${folder.path} from the list`}
              tooltip="Remove folder"
              data-guide={guideName("sources-remove-folder", i)}
              onclick={() => removeFolder(folder.path)}
            />
          </div>
        {/each}
        {#if view && !view.folders.length}<p class="muted none">{view.folders_empty}</p>{/if}
      </div>
      <div class="line">
        <Button bind:el={addFolder} icon="add" data-guide="sources-add-folder" onclick={() => void chooseFolder()}
          >Add a folder</Button
        >
        <Button icon="find" data-guide="sources-search-again" onclick={() => sources.scan(true)}>Search again</Button>
        <span class="muted small words" role="status" use:tip={view?.search_line}>{view?.search_line ?? ""}</span>
      </div>
    </section>
    <section class="databases" data-help="databases">
      <h2 class="w-head">Online databases</h2>
      <div class="line">
        <Field
          bind:value={sources.search}
          search
          class="grow"
          placeholder="Search databases…"
          data-guide="sources-search"
          oninput={() => void sources.draw()}
        />
        <Segmented
          items={SHOWS}
          bind:value={sources.show}
          small
          name="Show the databases"
          data-guide="sources-show"
          onchoose={() => void sources.draw()}
        />
      </div>
      <Databases bind:this={table} {sources} />
      <p class="muted small ends">
        <span>Lists update every 3 days. Curves download when you click Use or Preview.</span>
        <span class="count" role="status">{view?.db_line ?? ""}</span>
      </p>
    </section>
  </div>
  <Footer bind:this={foot}>
    {#snippet extras()}
      <Button icon="add" data-guide="sources-add-database" onclick={() => (adding = true)}>Add a database</Button>
      <Button
        icon="refresh"
        tooltip="Refresh database lists (not while offline)"
        data-guide="sources-update"
        onclick={() => sources.refresh(true)}>Update the lists</Button
      >
    {/snippet}
    {#snippet main()}
      <Button
        icon="folder"
        tooltip="Open the downloads folder"
        data-guide="sources-downloads"
        onclick={() => void sources.openDownloads()}
      />
    {/snippet}
  </Footer>
</main>
{#if adding}<AddDatabase {sources} onclose={() => (adding = false)} />{/if}

<style>
  .sources {
    display: flex;
    flex-direction: column;
    height: 100%;
  }
  .win-body {
    gap: 16px;
    padding: 12px 18px;
  }
  .w-head {
    margin: 0;
  }
  section {
    display: flex;
    flex-direction: column;
    gap: 8px;
    min-height: 0;
  }
  .databases {
    flex: 1;
  }
  /* (four folders in sight, fewer in a low window, more scroll: the databases keep the most room) */
  .folder-list {
    max-height: min(148px, 20vh);
    overflow: hidden auto;
    outline: none;
  }
  .folder {
    display: flex;
    align-items: center;
    gap: 12px;
    min-height: 37px;
    border-bottom: 1px solid var(--line);
  }
  .folder > .path {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .num {
    font-variant-numeric: tabular-nums;
  }
  .none {
    padding: 8px 0;
  }
  .line {
    display: flex;
    align-items: center;
    gap: 10px;
    min-width: 0;
  }
  .line > :global(*) {
    flex: none;
  }
  .line > :global(.grow),
  .line > .words {
    flex: 1;
    min-width: 0;
  }
  .words {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .ends {
    display: flex;
    justify-content: space-between;
    gap: 12px;
  }
  .ends > .count {
    white-space: nowrap;
  }
  .sources :global(.message-line .words) {
    white-space: normal;
  }
  .sources :global(.message-line .undo.gone) {
    display: none;
  }
  /* (at the window's smallest the buttons leave the message no room: it gets a line over them) */
  @media (max-width: 640px) {
    .sources :global(.win-foot) {
      flex-wrap: wrap;
    }
    .sources :global(.win-foot > .line:has(.words:not(:empty))) {
      order: -1;
      flex-basis: 100%;
    }
    .sources :global(.win-foot > .main) {
      margin-left: auto;
    }
  }
</style>
