<!-- Add a database: squig.link's list to choose from, or a web address of your own. A click on a database puts its
     address in the box, a double-click adds it. It stays open, for more than one. -->
<script lang="ts">
  import { onMount } from "svelte";
  import { Button, EmptyText, Field } from "../../lib/ui";
  import Frame from "../main/settings/Frame.svelte";
  import { urlKey, type Sources } from "./sources.svelte";

  let { sources, onclose }: { sources: Sources; onclose: () => void } = $props();
  /** Rows of squig.link's list drawn at once: more only show by a search. */
  const MOST = 60;

  let search = $state("");
  let url = $state("");
  let searchBox = $state<HTMLInputElement>();
  let button = $state<HTMLButtonElement>();

  const wanted = $derived(search.toLowerCase().split(/\s+/).filter(Boolean));
  const hits = $derived(
    (sources.directory ?? []).filter((d) => wanted.every((w) => `${d.name} ${d.type}`.toLowerCase().includes(w))),
  );
  const note = $derived(
    sources.offline
      ? "Offline: you can still add a database by URL"
      : sources.directoryFailed
        ? "You can still add a database by URL below"
        : sources.directory
          ? `${sources.directory.length} squig.link databases`
          : "",
  );
  // ("10 minutes": the lists' RETRY_AFTER, the time before a failed try asks squig.link again)
  const empty = $derived(
    sources.directory
      ? "No matches. Try a different search."
      : sources.offline
        ? "Offline: untick Offline in Settings to browse squig.link's list"
        : sources.directoryFailed
          ? "Couldn't load squig.link's list. Check your connection and reopen Sources in 10 minutes."
          : "Loading squig.link's list…",
  );

  async function add() {
    if (await sources.add(url, button)) url = "";
  }

  onMount(() => {
    void sources.readDirectory();
    searchBox?.focus();
  });
</script>

<Frame title="Add a database" guide="sources-add" width={520} {onclose}>
  <Field
    bind:el={searchBox}
    bind:value={search}
    search
    placeholder="Search by name or type (IEMs, 5128, headphones)…"
    data-guide="sources-add-search"
  />
  {#if note}<p class="muted small">{note}</p>{/if}
  <div class="box has-empty">
    <div class="list" role="listbox" aria-label="squig.link's databases" tabindex="0" data-guide="sources-add-list">
      <!-- (no key: the list is squig.link's, and two databases of one site can have the same address) -->
      {#each hits.slice(0, MOST) as d}
        {@const added = sources.added.has(urlKey(d.url))}
        <!-- svelte-ignore a11y_click_events_have_key_events (a click only fills the box below, which can be typed in) -->
        <div
          class={["one", url === d.url && "selected", added && "added"]}
          role="option"
          tabindex="-1"
          aria-selected={url === d.url}
          aria-disabled={added || undefined}
          onclick={() => {
            if (!added) url = d.url;
          }}
          ondblclick={() => {
            if (added) return;
            url = d.url;
            void add();
          }}
        >
          <span class="name">{d.name}</span><span class="ink2">{d.type}</span><span class="acc">{added ? "✓ Added" : ""}</span>
        </div>
      {/each}
      {#if hits.length > MOST}<p class="muted more">{hits.length - MOST} more: keep typing to filter</p>{/if}
    </div>
    <EmptyText rows={hits.length} text={empty} />
  </div>
  <div class="address">
    <Field
      bind:value={url}
      class="grow"
      placeholder="https://example.squig.link/"
      name="The database's address"
      data-guide="sources-add-url"
      onkeydown={(e) => {
        if (e.key !== "Enter") return;
        e.preventDefault();
        void add();
      }}
    />
    <Button bind:el={button} kind="accent" data-guide="sources-add-button" onclick={() => void add()}>Add</Button>
  </div>
</Frame>

<style>
  .box {
    height: 300px;
    min-height: 72px;
    flex-shrink: 1;
    margin: 0 -8px;
  }
  .list {
    height: 100%;
    overflow: hidden auto;
  }
  .one {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 90px 64px;
    gap: 8px;
    align-items: center;
    height: 32px;
    padding: 0 8px;
    border-radius: 6px;
  }
  .one:hover:not(.added) {
    background: var(--subtle);
  }
  .one.selected {
    background: var(--tint);
  }
  .one > .name {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .one.added > .name {
    color: var(--muted);
  }
  .more {
    padding: 6px 8px;
  }
  .address {
    display: flex;
    gap: 8px;
  }
  @media (forced-colors: active) {
    .one.selected {
      forced-color-adjust: none;
      color: HighlightText;
      background: Highlight;
    }
    .one.selected > .ink2 {
      color: HighlightText;
    }
  }
</style>
