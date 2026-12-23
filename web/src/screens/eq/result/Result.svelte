<!-- Your result (demo I): what the EQ shown is, how near the target it is, its name, and saving, copying or using it.
     The EQs made in this session and Number of filters choose another one. With no EQ only a line says how to get one,
     or that one is being calculated. -->
<script lang="ts">
  import { onMount, tick, untrack } from "svelte";
  import { Button, Dialog, Field, Icon, LongSelect, Menu, tip } from "../../../lib/ui";
  import { editingOf } from "../filters/editing.svelte";
  import type { MakeEq } from "../layout/eq.svelte";
  import Close from "../method/Close.svelte";
  import { methodOf } from "../method/way.svelte";
  import { numberText } from "../method/words";
  import { YourResult } from "./card.svelte";
  import * as w from "./words";

  let { eq }: { eq: MakeEq } = $props();
  const card = untrack(() => new YourResult(eq));
  const { runs } = card;
  onMount(() => () => card.end());

  const look = $derived(card.seen);
  const example = $derived(eq.guided?.run);
  const line = $derived(example?.line ?? (look ? w.lineOf(look.run, look.result, look.layouts) : ""));
  const elsewhere = $derived(look && !example ? w.madeForOther(look.run, eq.curves?.name, eq.inputs.active_target) : "");
  const numbers = $derived(eq.onPage.numbers);
  const note = $derived(look ? w.noteOf(look, eq.onPage.shown?.filters ?? [], numbers?.ear ?? null, elsewhere) : { words: "", asked: false });
  const db = (v: number | null | undefined, places: number, sign = "") =>
    typeof v === "number" ? `${sign}${w.fixed(v, places)} dB` : "–";

  // (methodOf's list isn't followed: this part is made after EQ method, which stands before it on the page)
  const running = $derived(methodOf(eq)?.seen.job.running ?? false);

  const made = $derived(
    (example ? [] : [...runs.list]).reverse().map((run) => {
      const mine = run.key === runs.run?.key;
      const changed = mine ? runs.edited : !!run.edit;
      const other = mine && !!elsewhere;
      // (the one shown says "edited" in its title, which has no room for it when made for something else)
      return { key: run.key, words: w.runRow(run, changed && (!mine || other), changed || other) };
    }),
  );
  const counts = $derived(look ? w.counts(look.run, look.result.id, elsewhere) : []);
  // (Equalizer APO plays the EQ from Use on device: a file does nothing for it)
  const apo = $derived(eq.setting("eq_app") === "apo");
  const formats = $derived(w.willSave((eq.setting("export") ?? {}) as Record<string, unknown>));

  let root = $state<HTMLElement>();
  let none = $state<HTMLElement>();
  let save = $state<HTMLButtonElement>();
  let keep = $state<HTMLButtonElement>();
  let use = $state<HTMLButtonElement>();
  let name = $state<HTMLInputElement>();

  $effect(() => {
    void eq.shown?.id;
    untrack(() => card.shownNow());
  });
  $effect(() => {
    const device = eq.curves?.name;
    if (device) untrack(() => card.follow(device));
  });
  $effect(() => {
    const mine = card.live !== null && card.live.id === eq.shown?.id;
    editingOf(eq).undoChanges = mine ? () => void card.undoLive() : null;
  });

  // (the panel has one scroll for both tabs: this one comes to the front from its top, wherever Choose was)
  let pane = untrack(() => eq.pane);
  $effect(() => {
    if (eq.pane === pane) return;
    pane = eq.pane;
    const panel = (root ?? none)?.closest(".panel");
    if (pane === "result" && panel) panel.scrollTop = 0;
  });

  /** Remove and Close can go with the EQ they were clicked on: the focus then goes to the nearest control that stays,
   * or to the panel's tab. */
  async function leaving(act: () => void): Promise<void> {
    act();
    await tick();
    if (document.activeElement !== document.body && document.activeElement?.isConnected) return;
    const next = root?.querySelector<HTMLElement>(".combo:not([disabled], [aria-disabled='true']), .btn.accent");
    (next ?? document.querySelector<HTMLElement>("[data-guide='pane'] [aria-selected='true']"))?.focus({ preventScroll: true });
  }

  function left(): void {
    card.left();
    // (a long name shows its start again, not where you were in it)
    if (name) name.scrollLeft = 0;
  }
</script>

{#if look}
  <section class="result" aria-label="Your result" bind:this={root}>
    {#if running}<p class="line running" data-guide="result-running">Calculating a new EQ…</p>{/if}
    <div class="head">
      <p class="title" use:tip={[line, note.asked ? note.words : ""].filter(Boolean).join("\n")} data-guide="result-title">
        {w.titleOf(look, elsewhere)}
      </p>
      {#if look.run.mode === "manual"}<Close onclose={() => void leaving(() => runs.close())} />{/if}
    </div>
    {#if elsewhere || example?.line}<p class="line" data-guide="result-line">{line}</p>{/if}

    <p
      class="error"
      use:tip={"Average difference from the target in the fit range"}
      data-guide="result-error"
      data-help="res.error"
    >
      Error&nbsp; {db(numbers?.rms, 2)}
    </p>
    {#if typeof eq.curves?.no_eq_rms === "number"}
      <p class="line without" data-guide="result-without">Without EQ: {db(eq.curves.no_eq_rms, 2)}</p>
    {/if}
    {#if note.words && !note.asked}<p class="line note" data-guide="result-note">{note.words}</p>{/if}
    <div class="numbers">
      <p use:tip={"Highest EQ boost, to prevent clipping"} data-guide="result-preamp" data-help="res.preamp">
        Pre-amp&nbsp; {db(numbers?.preamp, 1)}
      </p>
      <p data-guide="result-gain" data-help="res.boost">Maximum gain&nbsp; {db(numbers?.max_boost, 1, "+")}</p>
      <p data-guide="result-q" data-help="res.maxq">Maximum Q&nbsp; {numbers?.max_q ? numberText(numbers.max_q) : "–"}</p>
    </div>

    {#if made.length > 1}
      <div class="field">
        <span class="label">EQs that you made</span>
        <div class="row">
          <LongSelect
            choices={made}
            value={look.run.key}
            name="EQs that you made"
            tooltip="EQs from this session and History"
            onchoose={(key) => card.choose(key)}
            data-guide="made-eqs"
          />
          <Button
            kind="quiet"
            icon="remove"
            name="Remove"
            tooltip="Remove (saved EQs stay in History)"
            data-guide="made-remove"
            onclick={() => void leaving(() => card.remove())}
          />
        </div>
      </div>
    {/if}
    {#if look.run.mode !== "manual"}
      <div class="field">
        <span class="label">Number of filters</span>
        <LongSelect
          choices={counts}
          value={String(look.result.id)}
          name="Number of filters"
          disabled={counts.length < 2}
          onchoose={(id) => runs.select(Number(id))}
          data-guide="filter-count"
          data-help="fcounts"
        />
        {#if look.run.results.length > 1 && eq.shows("all_results")}
          <Button
            class="under"
            tooltip="Compare all results by filter count and max Q"
            data-guide="all-results"
            onclick={() => card.openResults()}>All {look.run.results.length} results</Button
          >
        {/if}
      </div>
    {/if}
    <div class="field">
      <span class="label">File name</span>
      <Field
        bind:el={name}
        bind:value={() => card.seenName, (text) => card.typed(text)}
        placeholder="Auto-generated name"
        name="File name"
        onblur={left}
        data-guide="file-name"
        data-help="x_name"
      />
      {#if formats === w.NO_FORMAT}<p class="line" data-guide="will-save">{formats}</p>{/if}
    </div>

    <div class="actions">
      <Button
        bind:el={save}
        class="save"
        kind={apo ? undefined : "accent"}
        icon="save"
        tooltip={formats}
        data-guide="save-filters"
        onclick={() => void card.save(save ?? null)}>Save filters</Button
      >
      <Button
        kind="quiet"
        icon="copy"
        name="Copy"
        tooltip="Copy as Equalizer APO text (kept in History)"
        data-guide="copy-filters"
        onclick={() => void card.copy()}
      />
      <Button
        kind="quiet"
        icon="folder"
        tooltip="Open the Saved EQs folder"
        data-guide="open-saved"
        onclick={() => void card.openFolder()}
      />
    </div>
    <div class="actions">
      <Button
        bind:el={use}
        kind={apo ? "accent" : undefined}
        class={card.menu ? "has-menu open" : "has-menu"}
        aria-haspopup="menu"
        aria-expanded={card.menu !== null}
        data-guide="use-on-device"
        data-help="#use-device"
        onclick={() => void card.openMenu()}>Use on device<Icon name="chevron_down" class="chev" /></Button
      >
      {#if eq.shows("compare")}
        <Button
          bind:el={keep}
          tooltip="Add it to EQs to compare (graph and Listen)"
          data-guide="keep-to-compare"
          onclick={() => void card.keep(keep ?? null)}>Keep to compare</Button
        >
      {/if}
    </div>
  </section>
  {#if card.menu && use}
    <Menu items={card.menu} anchor={use} name="Use on device" onclose={() => (card.menu = null)} />
  {/if}
{:else}
  <p class="line" bind:this={none} data-guide="no-result">
    {running ? "Calculating…" : eq.shows("manual") ? "Calculate an EQ or create a manual EQ first" : "Calculate an EQ first"}
  </p>
{/if}

<Dialog
  open={card.question !== null}
  danger
  title="Save filters"
  verb="Replace"
  onverb={() => card.question?.answer(true)}
  oncancel={() => card.question?.answer(false)}
>
  <p class="names">These files already exist in Saved EQs:</p>
  <ul class="names">
    {#each card.question?.names ?? [] as file (file)}<li>{file}</li>{/each}
  </ul>
  <p>Replace them? Change the file name to save separately.</p>
</Dialog>

<style>
  .head {
    display: flex;
    align-items: flex-start;
    gap: 8px;
  }
  .title {
    flex: 1;
    min-width: 0;
    font-size: 12px;
    font-weight: 600;
    line-height: 20px;
    overflow-wrap: anywhere;
  }
  .head > :global(.btn) {
    flex: none;
    margin: -6px -9px -6px 0;
    padding: 0 9px;
  }
  .line {
    color: var(--ink2);
    font-size: 12px;
    line-height: 18px;
    overflow-wrap: anywhere;
  }
  .head + .line {
    margin-top: 4px;
  }
  .running {
    margin-bottom: 8px;
  }
  .error {
    width: fit-content;
    margin-top: 14px;
    font-size: 30px;
    font-weight: 600;
    letter-spacing: -0.3px;
    line-height: 36px;
  }
  .without {
    margin-top: 2px;
  }
  .note {
    margin-top: 6px;
  }
  .numbers {
    margin-top: 10px;
    color: var(--ink2);
    line-height: 22px;
  }
  .numbers > p {
    width: fit-content;
  }
  .field {
    margin-top: 20px;
  }
  .label {
    display: block;
    margin-bottom: 6px;
    color: var(--muted);
    font-size: 11.5px;
    font-weight: 500;
  }
  .field :global(.combo),
  .field > :global(.textbox) {
    width: 100%;
  }
  /* (the longest number of filters shows whole in the narrow panel) */
  .field > :global(.combo) {
    gap: 4px;
  }
  .row {
    display: flex;
    align-items: center;
    gap: 2px;
  }
  .row > :global(.combo) {
    flex: 1;
    min-width: 0;
  }
  .row > :global(.btn) {
    flex: none;
  }
  .field > .line {
    margin-top: 6px;
  }
  .field > :global(.under) {
    margin-top: 8px;
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 4px 2px;
    margin-top: 14px;
  }
  .actions > :global(.save) {
    margin-right: 4px;
  }
  .actions + .actions {
    gap: 6px;
    margin-top: 10px;
  }
  .names {
    margin-bottom: 12px;
  }
  ul.names {
    max-height: 40vh;
    margin-top: 0;
    padding: 0;
    overflow: hidden auto;
    list-style: none;
    overflow-wrap: anywhere;
  }
  @media (forced-colors: active) {
    .head > :global(.btn) {
      margin-right: 0;
    }
  }
</style>
