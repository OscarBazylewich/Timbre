<!-- The devices (SH-DV-02 to 06): a dot, the name, and under it where the device is and its EQ. A click or ↑ ↓ Home End
     choose one. -->
<script lang="ts">
  import { EmptyText, tip } from "../../../lib/ui";
  import { newId } from "../../../lib/ui/dom";
  import type { Devices } from "./devices.svelte";

  let { devices }: { devices: Devices } = $props();
  const id = newId("devices");
  const rows = $derived(devices.view?.rows ?? []);
  const at = $derived(rows.findIndex((r) => r.key === devices.chosen));

  function choose(i: number) {
    const row = rows[i];
    if (!row) return;
    devices.choose(row.key);
    document.getElementById(`${id}-${i}`)?.scrollIntoView?.({ block: "nearest" });
  }

  function click(e: MouseEvent) {
    const row = (e.target as Element).closest<HTMLElement>(".list-row");
    if (row) choose(Number(row.dataset.row));
  }

  function key(e: KeyboardEvent) {
    const last = rows.length - 1;
    const to =
      e.key === "ArrowDown" ? Math.min(last, at + 1)
      : e.key === "ArrowUp" ? Math.max(0, at - 1)
      : e.key === "Home" ? 0
      : e.key === "End" ? last
      : null;
    if (to === null || e.ctrlKey || e.altKey || e.metaKey) return;
    e.preventDefault();
    choose(to);
  }
</script>

<div
  bind:this={devices.listEl}
  class="rows has-empty"
  role="listbox"
  tabindex="0"
  aria-label="Devices"
  aria-activedescendant={at >= 0 ? `${id}-${at}` : undefined}
  data-guide="dev-list"
  onclick={click}
  onkeydown={key}
>
  {#each rows as row, i (row.key)}
    <div
      id={`${id}-${i}`}
      class={["list-row", i === at && "selected"]}
      role="option"
      aria-selected={i === at}
      data-row={i}
      use:tip={row.tip}
    >
      <span class={["dot", row.dot]}></span>
      <span class="name">{row.name}</span>
      <span class="sub">{row.state} · {row.eq}</span>
    </div>
  {/each}
  <EmptyText rows={rows.length} text="No playback devices found. Connect one." />
</div>

<style>
  .rows {
    height: 100%;
    padding: var(--s4) var(--s3) var(--s4) var(--s4);
    overflow: hidden auto;
    scroll-padding: var(--s4);
  }
  .list-row + .list-row {
    margin-top: 2px;
  }
  .name,
  .sub {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .dot {
    grid-row: 1 / span 2;
    width: 7px;
    height: 7px;
    border-radius: 50%;
  }
  .playing {
    background: var(--good);
  }
  .connected {
    background: var(--accent);
  }
  .away {
    background: var(--muted);
  }
  .blocked {
    background: var(--warn);
  }
  @media (forced-colors: active) {
    .dot {
      forced-color-adjust: none;
    }
    .playing {
      background: Highlight;
    }
    .connected {
      background: LinkText;
    }
    .away {
      background: GrayText;
    }
    .blocked {
      background: CanvasText;
    }
    /* (the chosen row is filled with the highlight colour) */
    .selected .dot,
    .selected .sub {
      color: HighlightText;
    }
    .selected .dot {
      background: HighlightText;
    }
  }
</style>
