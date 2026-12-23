<!-- Your EQs to compare (demo I), at the end of Your result: this IEM's EQs, each with its colour, its name (a box), what
     it is, Graph and ✕, and the three ways to add one. -->
<script lang="ts">
  import { onMount, tick, untrack } from "svelte";
  import { on } from "../../../lib/api";
  import { Button, Check, Icon } from "../../../lib/ui";
  import type { MakeEq } from "../layout/eq.svelte";
  import { listenOf } from "./listen.svelte";
  import NameBox from "./NameBox.svelte";
  import Paste from "./Paste.svelte";
  import { colourOf, countWords, type Kept } from "./pins";
  import { whole } from "./whole";

  let { eq }: { eq: MakeEq } = $props();
  const compared = untrack(() => listenOf(eq)).compared;

  let rows = $state<HTMLElement>();
  const names = $state<(NameBox | null)[]>([]);
  let selected = $state<HTMLButtonElement>();
  let file = $state<HTMLButtonElement>();
  let paste = $state<HTMLButtonElement>();
  let pasting = $state(false);

  $effect(() => {
    const name = eq.curves?.name;
    if (name) untrack(() => compared.load(name));
  });
  $effect(() => {
    void [compared.list, compared.names, compared.device, eq.curves, eq.setting("site.sample_rate")];
    untrack(() => void compared.draw());
  });
  onMount(() => {
    eq.onUnpin = (name) => compared.removeNamed(name);
    const offs = [
      // (the box is told nothing when no other window takes the keyboard)
      on("window-hiding", () => names.forEach((n) => n?.keep())),
    ];
    return () => {
      for (const off of offs) off();
      eq.onUnpin = null;
    };
  });

  // (a ✕ that goes with the focus gives it to the ✕ now in its place, else to the one above, else to The selected EQ)
  $effect.pre(() => {
    void compared.list;
    const had = document.activeElement;
    const at = [...(rows?.querySelectorAll(".row") ?? [])].findIndex((r) => r.contains(had));
    if (at < 0) return;
    void tick().then(() => {
      if (had?.isConnected) return;
      const left = rows?.querySelectorAll<HTMLElement>(".row .x") ?? [];
      (left[Math.min(at, left.length - 1)] ?? selected)?.focus({ preventScroll: true });
    });
  });

  const about = (p: Kept) => [countWords(p.filters.length, p.engine), p.note].filter(Boolean).join(" · ");
</script>

<section class="sect" aria-label="Your EQs to compare" data-help="snd_list">
  <h2>Your EQs to compare</h2>
  {#if compared.list.length}
    <div class="rows" bind:this={rows} data-guide="compare-list">
      {#each compared.list as p, i (p.key)}
        <div class="row" role="group" aria-label={p.name}>
          <span class="mark" style:background={colourOf(p)} aria-hidden="true"></span>
          <NameBox
            bind:this={names[i]}
            name={p.name}
            guide={`compare-name:${i + 1}`}
            onname={(text) => compared.rename(p.key, text)}
          />
          <div class="what">
            <span class="muted about" use:whole={about(p)}>{about(p)}</span>
            <Check
              text="Graph"
              aria-label={`Show ${p.name} on the graph`}
              checked={p.shown}
              onchange={(e) => compared.show(p.key, e.currentTarget.checked)}
              data-guide={`compare-graph:${i + 1}`}
            />
          </div>
          <button
            type="button"
            class="btn quiet icon-only x"
            aria-label={`Remove ${p.name} from the EQs to compare`}
            data-guide={`compare-remove:${i + 1}`}
            onclick={() => void compared.remove(p.key)}><Icon name="close" /></button
          >
        </div>
      {/each}
    </div>
  {:else}
    <p class="muted none">
      {compared.device === null
        ? "Select a measurement"
        : eq.shows("compare")
          ? "No saved EQs yet. Click Keep to compare on a result, or add one below."
          : "No EQs to compare yet. Add one below."}
    </p>
  {/if}
  <div class="adds">
    <Button bind:el={selected} name="Add the selected EQ" data-guide="compare-add-selected" onclick={() => void compared.addSelected(selected)}>
      The selected EQ
    </Button>
    <Button bind:el={file} name="Add from an EQ file" data-guide="compare-add-file" onclick={() => void compared.addFile(file)}>
      From an EQ file
    </Button>
    <Button bind:el={paste} name="Add filters that you paste" data-guide="compare-add-paste" onclick={() => (pasting = true)}>
      Paste filters
    </Button>
  </div>
</section>

{#if pasting}
  <Paste
    onclose={() => {
      pasting = false;
      paste?.focus();
    }}
    onadd={(name, text) => void compared.addPasted(name, text, paste)}
  />
{/if}

<style>
  h2 {
    margin-bottom: 10px;
    font-size: 15px;
    font-weight: 600;
    line-height: 22px;
  }
  .rows {
    display: grid;
    gap: 14px;
    margin-bottom: var(--s4);
    overflow-anchor: none;
  }
  .row {
    display: grid;
    grid-template-columns: 14px minmax(0, 1fr) auto;
    align-items: center;
    gap: 2px 6px;
  }
  .mark {
    width: 10px;
    height: 10px;
    border-radius: 2px;
    forced-color-adjust: none;
  }
  .row > :global(.textbox) {
    width: 100%;
  }
  .what {
    display: flex;
    grid-area: 2 / 2;
    gap: 8px;
    align-items: center;
  }
  .row > .x {
    grid-area: 1 / 3;
  }
  .about {
    flex: 1;
    min-width: 0;
    padding-left: 10px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .none {
    margin-bottom: var(--s4);
  }
  .adds {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
</style>
