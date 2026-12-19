<!-- A table in demo I's look (Profiles): its headings small and gray over a hairline, rows with no lines, the one
     pointed at filled, the chosen one tinted with round ends. A click or ↑ ↓ Home End choose a row; a double-click or
     Enter opens it (onopen). With no rows, one gray line in its middle (empty). -->
<script lang="ts" module>
  export interface Column {
    key: string;
    title: string;
    /** figures, at the right */
    num?: boolean;
    width?: string;
  }
</script>

<script lang="ts" generics="R">
  import type { Snippet } from "svelte";
  import EmptyText from "./EmptyText.svelte";
  import { newId } from "./dom";
  import type { DataAttributes } from "./attrs";

  interface Props extends DataAttributes {
    columns: Column[];
    rows: R[];
    /** the chosen row's index, -1 for none */
    chosen?: number;
    name?: string;
    empty?: string;
    cell?: Snippet<[R, Column, number]>;
    onchoose?: (index: number) => void;
    onopen?: (index: number) => void;
  }
  let { columns, rows, chosen = $bindable(-1), name, empty = "", cell, onchoose, onopen, ...data }: Props = $props();

  const id = newId("table");
  let rowEls = $state<HTMLElement[]>([]);

  function choose(i: number) {
    if (i < 0 || i >= rows.length) return;
    if (chosen !== i) {
      chosen = i;
      onchoose?.(i);
    }
    rowEls[i]?.scrollIntoView?.({ block: "nearest" });
  }

  function key(e: KeyboardEvent) {
    const last = rows.length - 1;
    const to =
      e.key === "ArrowDown" ? Math.min(last, chosen + 1)
      : e.key === "ArrowUp" ? Math.max(0, chosen - 1)
      : e.key === "Home" ? 0
      : e.key === "End" ? last
      : null;
    if (to !== null) {
      choose(to);
      e.preventDefault();
    } else if (e.key === "Enter" && chosen >= 0 && onopen) {
      onopen(chosen);
      e.preventDefault();
    }
  }

  function text(row: R, column: Column): string {
    const v = (row as Record<string, unknown>)[column.key];
    return v == null ? "" : String(v);
  }
</script>

<div class="table-box has-empty">
  <table
    class="table"
    role="grid"
    aria-label={name}
    tabindex="0"
    aria-activedescendant={chosen >= 0 && chosen < rows.length ? `${id}-${chosen}` : undefined}
    onkeydown={key}
    {...data}
  >
    <thead>
      <tr>
        {#each columns as c (c.key)}
          <th class={[c.num && "num"]} style:width={c.width}>{c.title}</th>
        {/each}
      </tr>
    </thead>
    <tbody>
      {#each rows as row, i (i)}
        <tr
          bind:this={rowEls[i]}
          id={`${id}-${i}`}
          class={[i === chosen && "selected"]}
          aria-selected={i === chosen}
          onclick={() => choose(i)}
          ondblclick={() => onopen?.(i)}
        >
          {#each columns as c (c.key)}
            <td class={[c.num && "num"]}>
              {#if cell}{@render cell(row, c, i)}{:else}{text(row, c)}{/if}
            </td>
          {/each}
        </tr>
      {/each}
    </tbody>
  </table>
  <EmptyText rows={rows.length} text={empty} />
</div>

<style>
  .table-box {
    width: 100%;
    min-height: 120px;
  }
  table:focus {
    outline: none;
  }
</style>
