<!-- Other measurements of this model (demo J): every measurement of it that the online lists, This PC and the app have,
     ranked for your target, each with its reasons and its score; Use puts one in the app, or the average of those on
     one rig. Its title bar is Windows' (its X closes it, as Esc does). -->
<script lang="ts">
  import { onMount, tick, untrack } from "svelte";
  import { guideName } from "../../lib/api/conventions";
  import type { CmpItem } from "../../lib/api/types/CmpItem.gen";
  import { helpOf } from "../../lib/help";
  import { anyPopupOpen, Button, Check, Field, Fold, Footer, Select, WarningBar } from "../../lib/ui";
  import { usable } from "../../lib/ui/focus-back";
  import { fixed } from "../eq/result/words";
  import { boxes } from "../main/boxes.svelte";
  import MessageBox from "../main/MessageBox.svelte";
  import { hearsTimeLimit } from "../wait/ask";
  import Chart from "./Chart.svelte";
  import { Others } from "./others.svelte";
  import { aboutOf, barOf, emptyOf, notLoaded, onTargetRig, statusOf, tickWords, type Average } from "./ranked";

  /** `shown`: what a demo of the Guide shows of it, in the page: the window is only looked at then. It searches and
   * hears nothing, and takes no focus. */
  let { shown }: { shown?: Others } = $props();

  let foot = $state<Footer>();
  let model = $state<HTMLInputElement>();
  /** The card that the pointer is on: a measurement's hash. */
  let hot = $state<string | null>(null);
  let hotAverage = $state.raw<Average | null>(null);

  const say = (words: string, ms?: number) => foot?.say(words, ms);
  const others = untrack(() => shown) ?? new Others(say);
  const answer = $derived(others.answer);
  const status = $derived(others.status || (answer ? statusOf(answer) : ""));

  const RANKED = [
    ["Rig (max 40):", "Matches your target's rig, or how accurately it can be compensated."],
    ["Consensus (max 25):", "How closely it matches other measurements on the same rig."],
    ["Bass (max 15):", "Lower bass than others may indicate a seal leak."],
    ["Averaging (max 10):", "Multiple seatings and both channels."],
    ["Data (max 10):", "Frequency range, point density, and stereo (L/R) channels."],
  ] as const;

  onMount(() => {
    if (shown) return;
    boxes.clear();
    others.onNoModel = () => model?.focus();
    model?.focus();
    void others.start();
    const off = hearsTimeLimit({ from: "others", say });
    return () => {
      others.end();
      off();
    };
  });

  // (another answer: its cards are others')
  $effect.pre(() => {
    void answer;
    hot = null;
    hotAverage = null;
  });

  /** The Use last pressed: off while it works, it lost the focus, so the box that says why it was refused doesn't know
   * where to give it back. */
  let used: HTMLElement | null = null;
  const afterBox = () => (usable(used) ? used : model)?.focus({ preventScroll: true });

  /** A Use's button is off while it works, and has the focus back when it was refused and nothing else took it. */
  async function using(e: MouseEvent, use: (at: HTMLElement) => Promise<void>): Promise<void> {
    const at = e.currentTarget as HTMLElement;
    const had = document.activeElement === at;
    used = had ? at : null;
    await use(at);
    await tick();
    if (had && document.activeElement === document.body && usable(at)) at.focus({ preventScroll: true });
  }

  function keydown(e: KeyboardEvent) {
    if (shown || e.defaultPrevented || e.ctrlKey || e.altKey || e.metaKey || anyPopupOpen()) return;
    if (e.key === "Escape") {
      e.preventDefault();
      others.close();
    } else if (e.key === "Enter" && !e.repeat && document.activeElement === model) {
      e.preventDefault();
      void others.search();
    }
  }
</script>

<svelte:window onkeydown={keydown} />

{#snippet card(c: CmpItem, i: number)}
  <div
    class={["card", !i && "first"]}
    role="listitem"
    onpointerenter={() => (hot = c.hash)}
    onpointerleave={() => (hot = null)}
  >
    <span class="rank">{i + 1}</span>
    <div class="words">
      <p class="name">
        <b>{c.name}</b>{#if !i}{" "}<span class="good">· best for your target</span>{/if}
      </p>
      <p class={["about", answer && onTargetRig(answer, c) && "good"]}>{aboutOf(c)}</p>
      {#if c.reasons.length}
        <ul>
          {#each c.reasons as { sign, words }, k (k)}
            <li class={[sign === "+" && "good", sign === "−" && "bad"]}>{words}</li>
          {/each}
        </ul>
      {/if}
    </div>
    <div class="side">
      <span class="progress"><span style:width={`${barOf(c.score)}%`}></span></span>
      <span class="score"><b>{fixed(c.score, 0)}</b> / 100</span>
    </div>
    <Button
      kind={!i && !others.averages.length ? "accent" : "plain"}
      disabled={others.using !== null}
      data-guide={guideName("others-use", c.hash)}
      onclick={(e) => void using(e, (at) => others.use(c, at))}>Use</Button
    >
  </div>
{/snippet}

{#snippet average(a: Average, i: number)}
  {@const ticked = others.tickedOf(a)}
  <div
    class="card average"
    role="listitem"
    data-guide={guideName("others-average", a.rig)}
    onpointerenter={() => (hotAverage = a)}
    onpointerleave={() => (hotAverage = null)}
  >
    <p class="name"><b>{a.title}</b></p>
    {#each a.items as c (c.hash)}
      <Check
        checked={ticked.includes(c)}
        text={tickWords(c)}
        data-guide={guideName("others-tick", c.hash)}
        onchange={(e) => others.tick(a.rig, c.hash, (e.currentTarget as HTMLInputElement).checked)}
      />
    {/each}
    {#if a.notes.length}<p class="notes">{a.notes.join("\n")}</p>{/if}
    <div class="go">
      <Button
        kind={i ? "plain" : "accent"}
        disabled={others.using !== null || ticked.length < 2}
        data-guide={guideName("others-use-average", a.rig)}
        onclick={(e) => void using(e, () => others.useAverage(a))}
        >{others.using === a.rig
          ? "In progress…"
          : ticked.length > 1
            ? `Use the average of ${ticked.length}`
            : "Select 2 or more"}</Button
      >
    </div>
  </div>
{/snippet}

<main class="others">
  <div class="win-body">
    <div class="form">
      <span>Model</span>
      <div class="line">
        <Field
          bind:el={model}
          bind:value={others.typed}
          search
          class="grow"
          name="Model"
          placeholder="e.g., Truthear Gate"
          tooltip={helpOf("#cmp-q")?.line}
          data-guide="others-model"
          data-help="#cmp-q"
        />
        <Button disabled={others.searching} data-guide="others-search" onclick={() => void others.search()}>Search</Button>
      </div>
      <span>Rig of your target</span>
      <div class="line">
        <Select
          items={others.rigs}
          value={others.rig}
          name="Rig of your target"
          width={300}
          sort
          pinned={2}
          data-guide="others-rig"
          data-help="#cmp-rig"
          onchoose={(rig) => others.setRig(rig)}
        />
        <span class="target" data-guide="others-target">{others.target}</span>
      </div>
    </div>
    <p class="status" role="status" data-guide="others-status">{status}</p>
    {#if answer?.note}<WarningBar text={answer.note} data-guide="others-note" />{/if}
    <Chart {answer} averages={others.averages} {hot} mean={hotAverage ? others.tickedOf(hotAverage) : []} />
    <div class="found" data-guide="others-list">
      {#if answer}
        <div class="cards" role="list" aria-label="Measurements">
          {#each others.averages as a, i (a.rig)}{@render average(a, i)}{/each}
          {#each answer.items as c, i (c.hash)}{@render card(c, i)}{/each}
        </div>
        {#if !answer.items.length}<p class="none" data-empty>{emptyOf(answer)}</p>{/if}
        {#if answer.errors.length}
          {@const { lines, cause } = notLoaded(answer.errors)}
          <Fold title={`Not loaded (${answer.errors.length})`} data-guide="others-not-loaded">
            <div class="lines">
              {#each lines as words, i (i)}<p>{words}</p>{/each}
              {#if cause}<p class="cause">{cause}</p>{/if}
            </div>
          </Fold>
        {/if}
        {#if answer.links.length}
          <p class="links" data-guide="others-links">
            No direct download (click to open and trace a screenshot):
            {#each answer.links as l, i (i)}{#if i}{" · "}{/if}<button
                type="button"
                class="link"
                data-guide={guideName("others-link", encodeURIComponent(l.id || String(i)))}
                onclick={(e) => void others.openLink(l, e.currentTarget)}>{l.name}</button
              >{` (${[l.site, l.rig].filter(Boolean).join(", ")})`}{/each}
          </p>
        {/if}
      {/if}
    </div>
    <div class="ranked ring-room">
      <Fold title="How they're ranked" data-guide="others-ranked">
        <div class="lines">
          {#each RANKED as [what, why] (what)}<p><b>{what}</b> {why}</p>{/each}
          <p>Unit variation, fit, and ear tips also affect results.</p>
        </div>
      </Fold>
    </div>
  </div>
  <Footer bind:this={foot} />
</main>
{#if boxes.shown && !shown}
  {#key boxes.shown}
    <MessageBox
      title={boxes.shown.title}
      words={boxes.shown.words}
      onok={() => boxes.closed()}
      beside={afterBox}
    />
  {/key}
{/if}

<style>
  .others {
    display: flex;
    flex-direction: column;
    height: 100%;
  }
  /* (names of several lines in a low window: it scrolls rather than lose its end) */
  .win-body {
    overflow: hidden auto;
    padding: 12px 18px 8px;
    gap: 10px;
  }
  p {
    margin: 0;
    overflow-wrap: anywhere;
  }
  .form {
    display: grid;
    flex: none;
    grid-template-columns: max-content minmax(0, 1fr);
    gap: 10px 24px;
    align-items: center;
  }
  .line {
    display: flex;
    align-items: center;
    gap: 10px;
    min-width: 0;
  }
  .line > :global(.grow) {
    flex: 1;
  }
  .line > :global(.combo) {
    flex: 0 1 auto;
  }
  .target {
    flex: 1;
    min-width: 0;
    color: var(--muted);
    overflow-wrap: anywhere;
  }
  .status {
    flex: none;
    color: var(--muted);
  }
  .status:empty {
    display: none;
  }
  .good {
    color: var(--good);
  }
  .bad {
    color: var(--danger);
  }

  .found {
    flex: 4 1 0;
    min-height: 130px;
    overflow: hidden auto;
    scrollbar-gutter: stable;
    /* (the bar in the window's own margin: the cards end where the chart does) */
    margin: 0 -14px 0 calc(-1 * var(--ring-reach));
    padding: 0 4px var(--ring-reach) var(--ring-reach);
  }
  .cards {
    display: grid;
    gap: 6px;
  }
  .card {
    display: grid;
    grid-template-columns: 26px minmax(0, 1fr) 110px auto;
    gap: 0 14px;
    align-items: center;
    padding: 10px 12px;
    border-radius: 8px;
    background: var(--subtle);
  }
  .card:hover {
    background: var(--subtle-hover);
  }
  .card.first {
    background: var(--tint);
  }
  .rank {
    font-size: 16px;
    font-weight: 600;
    text-align: center;
  }
  .card:not(.first) > .rank {
    color: var(--ink2);
  }
  .name {
    line-height: 20px;
  }
  .name > b {
    font-weight: 600;
  }
  .about {
    font-size: 12px;
    line-height: 18px;
  }
  .about:not(.good) {
    color: var(--ink2);
  }
  ul {
    margin: 4px 0 0;
    padding-left: 16px;
    color: var(--ink2);
    font-size: 12px;
    line-height: 18px;
  }
  ul > .good {
    color: var(--good);
  }
  ul > .bad {
    color: var(--danger);
  }
  .side {
    display: grid;
    gap: 6px;
    justify-items: center;
  }
  .side > .progress {
    width: 100%;
  }
  .score {
    font-size: 12px;
    font-variant-numeric: tabular-nums;
  }
  .average {
    grid-template-columns: minmax(0, 1fr);
    gap: 4px;
  }
  .notes {
    color: var(--ink2);
    font-size: 12px;
    line-height: 18px;
    white-space: pre-line;
  }
  .go {
    display: flex;
    justify-content: flex-end;
  }
  .none {
    padding: 24px 16px;
    color: var(--muted);
    text-align: center;
  }
  .lines {
    display: grid;
    gap: 2px;
    padding: 0 0 8px 20px;
    color: var(--ink2);
    font-size: 12px;
    line-height: 18px;
  }
  .lines b {
    font-weight: 600;
  }
  .cause {
    margin-top: 8px;
  }
  .links {
    padding: 8px 0;
    color: var(--ink2);
  }
  .link {
    padding: 0;
    border: 0;
    background: none;
    color: var(--accent-text);
    font: inherit;
    text-align: left;
    text-decoration: underline;
    cursor: pointer;
  }
  /* (open in a low window: its words scroll, and the measurements stay in sight) */
  .ranked {
    flex: 0 1 auto;
    min-height: calc(40px + 2 * var(--ring-reach));
    margin: calc(-1 * var(--ring-reach));
    overflow: hidden auto;
  }
  .others :global(.message-line .words) {
    white-space: normal;
  }
  .others :global(.message-line .undo.gone) {
    display: none;
  }
  @media (forced-colors: active) {
    .card {
      border: 1px solid CanvasText;
    }
    .card.first {
      border: 2px solid Highlight;
      background: Canvas;
    }
    .link {
      color: LinkText;
    }
  }
</style>
