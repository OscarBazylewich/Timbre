<!-- The online databases (demo J's table) in their groups: what each measures, its rig, its curves, and a switch for
     whether Find searches it. A database's website opens by the arrow beside its name; one you added has a ✕.
     The table is one stop of Tab: ↑ ↓ move in it, Space switches, Enter opens the website (or folds a group), Delete
     takes one you added off the list. -->
<script lang="ts">
  import { tick } from "svelte";
  import { guideName } from "../../lib/api/conventions";
  import type { DatabaseGroup } from "../../lib/api/types/DatabaseGroup.gen";
  import type { DatabaseRow } from "../../lib/api/types/DatabaseRow.gen";
  import { Button, EmptyText, Icon, tip } from "../../lib/ui";
  import type { Sources } from "./sources.svelte";

  let { sources }: { sources: Sources } = $props();
  let el = $state<HTMLDivElement>();
  const groups = $derived(sources.view?.groups ?? []);

  type At = { key: string; group: DatabaseGroup; row?: DatabaseRow };
  const all = $derived<At[]>(
    groups.flatMap((group) => [
      { key: group.key, group },
      ...(sources.isFolded(group.key) ? [] : group.rows.map((row) => ({ key: row.url, group, row }))),
    ]),
  );
  const now = $derived(all.find((r) => r.key === sources.at));
  const idOf = (key: string) => `db-${encodeURIComponent(key)}`;

  function focus(): void {
    el?.focus({ preventScroll: true });
  }

  function keydown(e: KeyboardEvent) {
    // (a ✕ with the focus takes its own keys)
    if ((e.target as HTMLElement).closest("button") || e.ctrlKey || e.altKey || e.metaKey) return;
    const i = all.findIndex((r) => r.key === sources.at);
    const to = { ArrowDown: i + 1, ArrowUp: i < 0 ? 0 : i - 1, Home: 0, End: all.length - 1 }[e.key];
    if (to !== undefined) {
      sources.at = all[Math.max(0, Math.min(all.length - 1, to))]?.key ?? null;
      void tick().then(() => document.getElementById(idOf(sources.at ?? ""))?.scrollIntoView?.({ block: "nearest" }));
    } else if (e.key === " " && now) {
      if (now.row) sources.turn(now.row);
      else sources.turnGroup(now.group);
    } else if (e.key === "Enter" && now) {
      if (now.row) void sources.website(now.row.url);
      else sources.fold(now.key);
    } else if (e.key === "Delete" && now?.row?.extra) {
      sources.remove(now.row);
    } else return;
    e.preventDefault();
  }

  /** The row under a press: the keys go on from it, and the focus stays in the table. */
  function pressed(e: MouseEvent) {
    const target = e.target as HTMLElement;
    const key = target.closest<HTMLElement>("[data-key]")?.dataset.key;
    if (!key || target.closest("[data-guide^='sources-remove']")) return;
    sources.at = key;
    focus();
  }

  function remove(row: DatabaseRow) {
    sources.remove(row);
    // (its button goes with the row)
    focus();
  }
</script>

{#snippet onOff(state: "on" | "off" | "mixed", name: string, guide: string, turn: () => void)}
  <button
    type="button"
    class="turn"
    role={state === "mixed" ? "checkbox" : "switch"}
    aria-checked={state === "mixed" ? "mixed" : state === "on"}
    aria-label={name}
    tabindex="-1"
    data-guide={guide}
    use:tip={{ on: "Searched", off: "Not searched", mixed: "Some are searched" }[state]}
    onclick={turn}><span class={["switch", state === "on" && "on", state === "mixed" && "mixed"]}></span></button
  >
{/snippet}

<div class="head cols" aria-hidden="true">
  <span class="name">Database</span><span></span><span></span><span>Type</span><span>Rig</span><span class="num">Curves</span>
</div>
<div class="box has-empty">
  <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
  <div
    bind:this={el}
    class="s-list"
    role="treegrid"
    aria-label="Online databases"
    aria-activedescendant={now ? idOf(now.key) : undefined}
    tabindex="0"
    data-guide="sources-databases"
    data-help="databases"
    onkeydown={keydown}
    onclick={pressed}
  >
    {#each groups as group (group.key)}
      {@const open = !sources.isFolded(group.key)}
      <div
        id={idOf(group.key)}
        class={["s-row group", sources.at === group.key && "selected"]}
        data-key={group.key}
        role="row"
        aria-expanded={open}
        aria-selected={sources.at === group.key}
      >
        <!-- svelte-ignore a11y_click_events_have_key_events (the table's keys) -->
        <span
          class="title"
          role="gridcell"
          tabindex="-1"
          onclick={() => sources.fold(group.key)}><Icon name={open ? "chevron_down" : "chevron_right"} /><b>{group.title}</b></span
        >
        <span class="muted small" role="gridcell">{group.line}</span>
        <span role="gridcell"
          >{@render onOff(group.tick, group.title, guideName("sources-group", group.key), () => sources.turnGroup(group))}</span
        >
      </div>
      {#if open}
        {#each group.rows as row (row.url)}
          <div
            id={idOf(row.url)}
            class={["s-row cols", sources.at === row.url && "selected"]}
            data-key={row.url}
            role="row"
            aria-selected={sources.at === row.url}
          >
            <span class="name" role="gridcell" use:tip={row.name}>{row.name}</span>
            <span role="gridcell">
              <Button
                icon="open_new"
                class="site"
                name={`Open the website of ${row.name}`}
                tooltip="Open its website"
                tabindex={-1}
                data-guide={guideName("sources-website", encodeURIComponent(row.url))}
                onclick={() => void sources.website(row.url)}
              />
            </span>
            <span role="gridcell">
              {#if row.extra}
                <Button
                  icon="close"
                  class="site"
                  name={`Remove ${row.name} from the list`}
                  tooltip="Remove database"
                  data-guide={guideName("sources-remove", encodeURIComponent(row.url))}
                  onclick={() => remove(row)}
                />
              {/if}
            </span>
            <span class="ink2" role="gridcell">{row.type}</span>
            <span class="ink2" role="gridcell">{row.rig}</span>
            <span class={["num", row.error ? "err" : "ink2"]} role="gridcell" use:tip={row.error}>{row.curves}</span>
            <span role="gridcell"
              >{@render onOff(row.on ? "on" : "off", row.name, guideName("sources-switch", encodeURIComponent(row.url)), () =>
                sources.turn(row),
              )}</span
            >
          </div>
        {/each}
      {/if}
    {/each}
  </div>
  <EmptyText rows={groups.length} text={sources.failed || (sources.view?.nothing ?? "")} />
</div>

<style>
  .box {
    flex: 1;
    min-height: 110px;
    margin: 0 -8px;
  }
  .s-list {
    height: 100%;
    overflow: hidden auto;
    overflow-anchor: none;
    scrollbar-gutter: stable;
  }
  .cols {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 26px 26px 80px 44px 132px 32px;
    column-gap: 8px;
    align-items: center;
  }
  .s-row {
    min-height: 36px;
    padding: 0 8px;
    border-bottom: 1px solid var(--line);
  }
  .s-row:hover {
    background: var(--subtle);
  }
  .s-row.selected {
    background: var(--tint);
  }
  .s-row > * {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  /* (a button's focus ring goes round it) */
  .s-row > :has(> :global(button)) {
    overflow: visible;
  }
  .group {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .title {
    flex: 1;
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .title > b {
    font-weight: 600;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .title > :global(svg) {
    width: 12px;
    height: 12px;
  }
  .name {
    padding-left: 20px;
    font-weight: 500;
  }
  .num {
    text-align: right;
    font-variant-numeric: tabular-nums;
  }
  .head {
    /* (as wide as the rows: the list keeps room for its scroll bar) */
    margin-right: 10px;
    font-size: 12px;
    color: var(--muted);
  }
  .head > .name {
    padding-left: 20px;
    font-weight: 400;
  }
  .turn {
    display: block;
    padding: 7px 0;
    border: 0;
    background: none;
  }
  .turn > .switch {
    display: block;
  }
  .switch.mixed::after {
    left: 10px;
  }
  .s-list :global(.site) {
    width: 26px;
    height: 26px;
  }
  .s-list :global(.site svg) {
    width: 13px;
    height: 13px;
  }
  @media (max-width: 640px) {
    .cols {
      grid-template-columns: minmax(0, 1fr) 26px 26px 78px 38px 122px 32px;
      column-gap: 4px;
    }
  }
  @media (forced-colors: active) {
    .s-row.selected {
      forced-color-adjust: none;
      color: HighlightText;
      background: Highlight;
    }
    .s-row.selected .ink2,
    .s-row.selected .muted,
    .s-row.selected :global(.site) {
      color: HighlightText;
    }
    .switch {
      border: 1px solid ButtonText;
    }
    .switch:not(.on, .mixed) {
      background: ButtonFace;
    }
    .switch::after {
      top: 2px;
      background: ButtonText;
    }
    .switch.on::after {
      background: HighlightText;
    }
  }
</style>
