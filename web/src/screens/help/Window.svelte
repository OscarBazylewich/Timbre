<!-- The Help window (GH-H01 to H16; demo J's Help): the search box and the contents in a column at the left, one page
     at a time beside them. It opens at the entry asked for (F1 in a window, a link elsewhere), else at How to make
     an EQ the first time and at the page it showed after. One Help for the whole app: Rust shows it again with the
     newest entry (help-entry), which wins over the one it was opened with. -->
<script lang="ts">
  import { onMount } from "svelte";
  import { call } from "../../lib/api/call";
  import { on } from "../../lib/api/events";
  import Field from "../../lib/ui/Field.svelte";
  import ContentsTree from "../../lib/help/ContentsTree.svelte";
  import HelpPage from "../../lib/help/HelpPage.svelte";
  import { Contents } from "../../lib/help/contents";
  import { f1Keys } from "../../lib/help/f1";

  const contents = new Contents();
  let view = $state(contents.view());
  let typed = $state("");
  /** The page shows once the entry it opens at is known, so no other page flashes first. */
  let started = $state(false);
  let page: HTMLElement | undefined = $state();
  let box: HTMLInputElement | undefined = $state();

  function changed() {
    view = contents.view();
  }

  function go(entry: string | null | undefined) {
    if (!entry) return;
    contents.showEntry(entry);
    typed = contents.search;
    changed();
  }

  function search() {
    contents.setSearch(typed);
    changed();
  }

  // (Field's ✕ sends its input event before Svelte has emptied the box, so bind:value read the old words back and the
  // search stayed: the box is emptied first, in the click's capture phase)
  function clearFirst(e: MouseEvent) {
    if (box && e.target instanceof Element && e.target.closest("button.clear")) box.value = "";
  }

  // (each page drawn from its top, unless drawn again where it was: a search that keeps the entry shown, the search
  // cleared. A group opened or closed draws no page: the page stays where it was)
  let drawn = 0;
  $effect(() => {
    const n = view.shown;
    if (!page || n === drawn) return;
    drawn = n;
    if (!view.keep) page.scrollTop = 0;
  });

  onMount(() => {
    let came = false;
    // (listened before the args are read: an entry asked for in between would be lost otherwise)
    const stop = on("help-entry", (entry) => {
      came = true;
      go(entry);
      started = true;
    });
    call("win_args")
      .then((args) => {
        const entry = (args as { entry?: string | null } | null)?.entry;
        if (!came) go(entry);
      })
      .catch(() => {})
      .finally(() => {
        started = true;
      });
    const f1 = f1Keys("help");
    return () => {
      stop();
      f1();
    };
  });
</script>

{#if started}
  <main class="help">
    <nav class="help-nav" onclickcapture={clearFirst}>
      <Field search bind:value={typed} bind:el={box} placeholder="Search Help…" oninput={search} data-guide="help-search" />
      <ContentsTree {contents} {view} {changed} />
    </nav>
    <!-- (named for a screen reader, and scrolled by the keys: Tab reaches it) -->
    <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
    <article class="help-page" bind:this={page} aria-label="Help page" tabindex="0" data-guide="help-page">
      <HelpPage page={view.page} noResults={view.noResults} onEntry={go} />
    </article>
  </main>
{/if}

<style>
  .help {
    display: grid;
    grid-template-columns: 270px minmax(0, 1fr);
    height: 100%;
  }
  .help-nav {
    display: flex;
    flex-direction: column;
    gap: 10px;
    min-height: 0;
    padding: 14px 10px 10px 14px;
    border-right: 1px solid var(--line);
  }
  .help-nav :global(.textbox.search) {
    flex: none;
  }
  .help-page {
    min-height: 0;
    overflow-y: auto;
    padding: 16px 28px 24px;
  }
</style>
