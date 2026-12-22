<!-- Devices (SH-DV, demo I's Devices): the devices at the left, the chosen one's card at the right, a hairline between
     them that can be dragged. -->
<script lang="ts">
  import { onMount, untrack } from "svelte";
  import type { ScreenProps } from "../screens";
  import { notOpened } from "../shell.svelte";
  import Card from "./Card.svelte";
  import { CARD_LEAST, Devices, LIST_LEAST } from "./devices.svelte";
  import List from "./List.svelte";

  let { shell, shown }: ScreenProps = $props();
  // svelte-ignore state_referenced_locally
  const devices = new Devices(shell); // (the window has one shell)

  onMount(() => devices.start());
  $effect(() => {
    const now = shown; // (only this: a new card asks for its own line)
    untrack(() => devices.shows(now));
  });
  $effect(() => {
    if (shell.goal?.screen !== "devices") return;
    const device = shell.takeGoal("devices")?.device;
    if (device) untrack(() => devices.choose(device));
  });

  let listBox = $state<HTMLElement>();
  let from: { x: number; width: number } | null = null;
  const drag = {
    start(e: PointerEvent & { currentTarget: HTMLElement }) {
      if (e.button !== 0 || !listBox) return;
      from = { x: e.clientX, width: listBox.offsetWidth };
      e.currentTarget.setPointerCapture(e.pointerId);
      e.preventDefault(); // (the focus stays where it was)
    },
    move(e: PointerEvent) {
      if (!from || !listBox?.parentElement) return;
      const most = listBox.parentElement.clientWidth - CARD_LEAST - 1;
      devices.width = Math.max(LIST_LEAST, Math.min(from.width + e.clientX - from.x, most));
    },
    end() {
      from = null;
    },
  };
</script>

{#if devices.view}
  <div class="devices" style:--list={`${devices.width}px`} style:--list-least={`${LIST_LEAST}px`} style:--card-least={`${CARD_LEAST}px`}>
    <div class="list" bind:this={listBox}><List {devices} /></div>
    <div
      class="line"
      role="presentation"
      onpointerdown={drag.start}
      onpointermove={drag.move}
      onpointerup={drag.end}
      onpointercancel={drag.end}
    ></div>
    <div class="details" bind:this={devices.cardEl}>
      {#if devices.card}<Card {shell} {devices} card={devices.card} />{/if}
    </div>
  </div>
{:else if devices.error !== null}
  <p class="middle muted" role="alert">{notOpened(shell.name("devices"), devices.error, shell.log)}</p>
{/if}

<style>
  .devices {
    display: grid;
    grid-template-columns: clamp(var(--list-least), var(--list), 100% - var(--card-least) - 1px) 1px minmax(0, 1fr);
    grid-template-rows: minmax(0, 1fr);
    height: 100%;
  }
  .list {
    min-width: 0;
  }
  .line {
    position: relative;
    margin-top: var(--s4);
    background: var(--line);
    cursor: col-resize;
    touch-action: none;
  }
  /* (wider to take hold of than the line that shows) */
  .line::before {
    content: "";
    position: absolute;
    inset: 0 -4px;
  }
  .line:hover,
  .line:active {
    background: var(--strong);
  }
  .details {
    padding: 20px var(--page-pad) var(--page-pad) var(--s6);
    overflow: hidden auto;
    /* (a profile's row taken away at the top of the view: the next one comes into its place, under the pointer) */
    overflow-anchor: none;
    /* (a control the keyboard goes to scrolls in with its focus ring) */
    scroll-padding: 8px;
  }
  @media (forced-colors: active) {
    .line {
      background: CanvasText;
    }
  }
</style>
