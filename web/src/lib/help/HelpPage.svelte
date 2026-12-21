<!-- One page of Help (help_window.show_page): the start (how to make an EQ, its 5 steps numbered), All settings (its
     line and its groups as links), a group (its entries as links; a group of settings has each entry in full), or one
     entry (its words, then its Related links in gray), or the words of a search with no result. Its links open their
     entry (onEntry). The words are text only, never HTML. Headings and spacing are demo J's Help. -->
<script lang="ts">
  import { BY_ID, DATA, SECTIONS, SETTINGS, SETTINGS_FROM, START, type Entry } from "./data";

  let { page, noResults = false, onEntry }: { page: string; noResults?: boolean; onEntry: (id: string) => void } =
    $props();

  const group = $derived(SECTIONS.find((s) => s.id === page));
  const entry = $derived(BY_ID.get(page));

  /** The Related links that open an entry. */
  const related = (e: Entry) => e.see.filter((s) => BY_ID.has(s));

  function go(e: MouseEvent, id: string) {
    e.preventDefault();
    onEntry(id);
  }
</script>

{#snippet link(id: string, title: string, from: string)}
  <a href={`#${id}`} data-guide={`help-link:${from}>${id}`} onclick={(e) => go(e, id)}>{title}</a>
{/snippet}

{#snippet body(e: Entry)}
  {#each e.body as part, i (i)}
    {#if typeof part === "string"}
      <p>{part}</p>
    {:else}
      <ul>
        {#each part as item, j (j)}<li>{item}</li>{/each}
      </ul>
    {/if}
  {/each}
  {#if related(e).length}
    <!-- (the words between the links as expressions: Svelte drops spaces at a block's ends) -->
    <p class="related">
      {"Related: "}{#each related(e) as id, i (id)}{#if i}{", "}{/if}{@render link(id, BY_ID.get(id)?.title ?? id, e.id)}{/each}
    </p>
  {/if}
{/snippet}

{#if noResults}
  <p class="muted">No results matching all words. Try fewer words.</p>
{:else if page === START}
  <h2>How to make an EQ</h2>
  <p class="muted">{DATA.intro}</p>
  <ol>
    {#each DATA.steps as step, i (i)}<li>{step}</li>{/each}
  </ol>
{:else if page === SETTINGS}
  <h2>All settings</h2>
  <p class="muted">{DATA.settings_intro}</p>
  <ul>
    {#each SECTIONS.slice(SETTINGS_FROM) as s (s.id)}<li>{@render link(s.id, s.title, SETTINGS)}</li>{/each}
  </ul>
{:else if group && group.id.startsWith("sg-")}
  <h2>{group.title}</h2>
  {#each group.entries as e (e.id)}
    <section class="entry" id={e.id}>
      <h3>{e.title}</h3>
      {@render body(e)}
    </section>
  {/each}
{:else if group}
  <h2>{group.title}</h2>
  <ul>
    {#each group.entries as e (e.id)}<li>{@render link(e.id, e.title, group.id)}</li>{/each}
  </ul>
{:else if entry}
  <h2>{entry.title}</h2>
  {@render body(entry)}
{/if}

<style>
  h2 {
    font-size: 20px;
    line-height: 30px;
    font-weight: 600;
    margin: 0 0 12px;
  }
  h3 {
    font-size: 15px;
    line-height: 22px;
    font-weight: 600;
    margin: 22px 0 8px;
  }
  .entry:first-of-type h3 {
    margin-top: 4px;
  }
  p,
  ul,
  ol {
    max-width: 62ch;
    line-height: 1.7;
    margin: 0 0 14px;
  }
  ul,
  ol {
    padding-left: 22px;
  }
  li + li {
    margin-top: 2px;
  }
  .related {
    color: var(--ink2);
  }
  a {
    color: var(--accent-text);
    text-decoration: underline;
    text-underline-offset: 2px;
  }
  a:hover {
    text-decoration-thickness: 2px;
  }
  /* (a link reached with Tab: the app's ring, as on a button: theme\focus.css) */
  :global(html[data-keys]:not([data-guide-shows])) a:focus-visible {
    outline: 2px solid var(--focus-outer);
    outline-offset: 1px;
    box-shadow: 0 0 0 1px var(--focus-inner);
    border-radius: 2px;
  }
</style>
