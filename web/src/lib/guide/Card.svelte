<!-- The Guide's card, as demo J draws it: the step's place in the Guide (a click opens the list of steps), its title and
     words, its demo's numbered lines (one at a time while it plays), and the buttons. The buttons take no focus from a
     press; Tab goes round them, and the Guide's keys press nothing here but Enter and Space on the one Tab is on. -->
<script lang="ts">
  import Button from "../ui/Button.svelte";
  import Icon from "../ui/Icon.svelte";
  import { tip } from "../ui/tooltip";
  import type { Face, Guide } from "./guide.svelte";
  import { sized } from "./measure";

  let { guide, face }: { guide: Guide; face: Face } = $props();

  const PAUSE = "Pause or continue the demo (P)";
  const AWAY =
    "The demo waits while you scroll. Continue (P) scrolls the page to the demo, and the demo continues.";
  const again = $derived(
    guide.glide ? (guide.playing ? "Play again" : "Play demo") : "Show the steps",
  );
  const lines = $derived(
    (face.lines ?? [])
      .map((text, n) => ({ n, text: guide.playing && n === guide.line && guide.said ? guide.said : text }))
      .filter(({ n }) => !guide.playing || n === guide.line),
  );
</script>

<div
  bind:this={guide.cardEl}
  class={["guide-card", guide.brief && "narrow", guide.brief === 2 && "brief"]}
  style:left={`${guide.card.x}px`}
  style:top={`${guide.card.y}px`}
  use:sized={() => guide.place()}
>
  <div class="top">
    <button
      type="button"
      class="steps"
      aria-label="Steps"
      aria-haspopup="dialog"
      aria-expanded={guide.listOpen}
      data-guide="guide-steps"
      use:tip={"Go to a step"}
      onclick={() => (guide.listOpen ? guide.closeList() : guide.openList())}
    >
      <span>{face.step.chapter ? `${face.step.chapter} · ` : ""}{guide.i + 1} of {guide.steps.length}</span>
      <Icon name="chevron_down" class="chev" />
    </button>
    <Button
      icon="close"
      name="Close the Guide"
      tooltip="Close the Guide (Esc)"
      data-guide="guide-close"
      onclick={() => void guide.end()}
    />
  </div>
  <span
    class="progress"
    role="progressbar"
    aria-label="Steps"
    aria-valuemin="0"
    aria-valuemax={guide.steps.length}
    aria-valuenow={guide.i + 1}
    aria-valuetext={`${guide.i + 1} of ${guide.steps.length}`}
    ><span style:width={`${((guide.i + 1) / guide.steps.length) * 100}%`}></span></span
  >
  <!-- (in a small window a long step scrolls between its bar and its buttons) -->
  <div class="middle" data-scrolls>
    <div aria-live="polite">
      <h3>{face.title}</h3>
      <p class="words">{face.text}</p>
    </div>
    {#if lines.length}
      <ol class="lines" class:playing={guide.playing}>
        {#each lines as { n, text } (n)}<li>{n + 1}. {text}</li>{/each}
      </ol>
    {/if}
  </div>
  {#if face.step.buttons?.length || guide.last}
    <div class="row gap own">
      {#each face.step.buttons ?? [] as b (b.text)}
        <Button data-guide="guide-own" onclick={() => guide.press(b.act)}>{b.text}</Button>
      {/each}
      <span class="grow"></span>
      {#if guide.last}<Button data-guide="guide-again" onclick={() => void guide.go(0)}>Start again</Button>{/if}
    </div>
  {/if}
  <div class="row gap foot">
    {#if face.lines}
      <Button
        icon={guide.glide ? (guide.playing ? "refresh" : "play") : "list"}
        name={again}
        tooltip="Play this step's demo again (R)"
        data-guide="guide-play"
        onclick={() => guide.play()}
      />
      {#if guide.playing}
        <Button
          icon={guide.paused ? "play" : "pause"}
          name={guide.paused ? "Continue" : "Pause"}
          tooltip={guide.away ? AWAY : PAUSE}
          data-guide="guide-pause"
          onclick={() => guide.pause()}
        />
        <Button data-guide="guide-stop" onclick={() => guide.stopDemo()}>Stop demo</Button>
      {/if}
    {/if}
    <span class="grow"></span>
    <Button data-guide="guide-back" disabled={guide.i <= 0} onclick={() => guide.back()}>Back</Button>
    <Button kind="accent" data-guide="guide-next" onclick={() => guide.next()}>{guide.last ? "Done" : "Next"}</Button>
  </div>
  {#if face.lines}<p class="ink2 small note">Demo · your work does not change</p>{/if}
</div>

<style>
  .guide-card {
    position: absolute;
    display: flex;
    flex-direction: column;
    width: 400px;
    max-width: calc(100% - 16px);
    max-height: calc(100% - 16px);
    padding: 14px 16px;
    background: var(--menu);
    border: 1px solid var(--line);
    border-radius: 12px;
    box-shadow: 0 14px 40px rgb(0 0 0 / 0.5);
  }
  .guide-card.narrow {
    width: 360px;
  }
  .brief :is(h3, .words, .own, .note) {
    display: none;
  }
  .guide-card > * {
    flex: none;
  }
  .guide-card > .middle {
    flex: 0 1 auto;
    min-height: 0;
    overflow: hidden auto;
  }
  .top {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
  }
  .steps {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
    height: 28px;
    margin-left: -6px;
    padding: 0 6px;
    color: var(--ink2);
    font: inherit;
    background: none;
    border: 0;
    border-radius: 6px;
    cursor: default;
  }
  .steps:hover {
    color: var(--ink);
    background: var(--field-hover);
  }
  .steps > span {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .steps > :global(.chev) {
    width: 11px;
    height: 11px;
  }
  .progress {
    margin-top: 8px;
  }
  h3 {
    margin: 12px 0 4px;
    font-size: 15px;
    font-weight: 600;
  }
  .words {
    white-space: pre-line;
    overflow-wrap: anywhere;
  }
  .lines {
    margin: 10px 0 0;
    padding: 0;
    color: var(--ink2);
    list-style: none;
    overflow-wrap: anywhere;
  }
  .playing > li {
    padding: 5px 10px;
    color: var(--ink);
    font-weight: 500;
    background: var(--tint);
    border-radius: 6px;
  }
  .own {
    margin-top: 14px;
  }
  .foot {
    flex-wrap: nowrap;
    margin-top: 16px;
  }
  .own + .foot {
    margin-top: 8px;
  }
  .guide-card :global(.btn:not(.accent, .icon-only)) {
    background: var(--field);
  }
  .guide-card :global(.btn:not(.accent, .icon-only):hover:not(:disabled)) {
    background: var(--field-hover);
  }
  .note {
    margin-top: 8px;
  }
  @media (forced-colors: active) {
    .playing > li {
      color: HighlightText;
      background: Highlight;
      forced-color-adjust: none;
    }
  }
</style>
