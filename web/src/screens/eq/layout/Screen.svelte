<!-- Make an EQ (demo I): the graph column, the panel with Choose and Your result, and the Listen bar under both. Its
     state is eq.svelte.ts; the parts of other units go in the places that slots.ts lists. -->
<script lang="ts">
  import { onMount, tick, untrack } from "svelte";
  import { call } from "../../../lib/api";
  import { fault } from "../../../lib/api/faults";
  import { anyPopupOpen, Dialog, Segmented } from "../../../lib/ui";
  import { onFileDrop } from "../../tracer/drops";
  import type { ScreenProps } from "../../main/screens";
  import { offerMove } from "../../main/settings/folder";
  import { savesWait } from "../../main/settings/saves";
  import Choose from "./Choose.svelte";
  import { MakeEq } from "./eq.svelte";
  import GraphColumn from "./GraphColumn.svelte";
  import { keyDown } from "./keys";
  import { dropped, replacing } from "./pictures.svelte";
  import { savesDone } from "./saves";
  import Slot from "./Slot.svelte";
  import { loadParts, type PartLoaders, type Parts } from "./slots";

  let { shell, shown, from }: ScreenProps & { from?: PartLoaders } = $props();
  const eq = untrack(() => new MakeEq(shell));
  let parts = $state.raw<Parts | null>(null);

  const TABS = [
    { value: "choose" as const, text: "Choose" },
    { value: "result" as const, text: "Your result" },
  ];

  /** An older copy's files offered first, so the page opens with them. False: the app starts again. */
  async function moved(): Promise<boolean> {
    try {
      return await offerMove(shell.app.documents);
    } catch (e) {
      fault("Couldn't look for an older copy's files", e);
      return true;
    }
  }

  async function open(): Promise<void> {
    const loading = loadParts(from);
    // (a page made again after its web view went: asked when the app started)
    if (!shell.kept("eq") && !(await moved())) return;
    await eq.start();
    parts = await loading;
    await tick();
    shell.eqReady({ guide: () => eq.guide?.start(), guideShows: () => eq.guide?.shows?.() ?? false });
  }

  onMount(() => {
    let live = true;
    open().catch((e: unknown) => {
      if (live) shell.eqFailed(e);
    });
    const keys = (e: KeyboardEvent) => {
      if (shown) keyDown(eq, e);
    };
    const back = () => void eq.historyAgain();
    const drops = onFileDrop("main", (paths) => {
      if (eq.ready && shown && !anyPopupOpen()) void dropped(eq, paths);
    });
    const waits = savesWait(async () => {
      await eq.editsDone();
      await savesDone();
    });
    window.addEventListener("keydown", keys);
    window.addEventListener("focus", back);
    return () => {
      live = false;
      drops();
      waits();
      window.removeEventListener("keydown", keys);
      window.removeEventListener("focus", back);
      replacing.question?.answer(false);
      eq.end();
    };
  });

  $effect(() => {
    const { features } = shell.app;
    untrack(() => eq.featuresChanged(features));
  });

  $effect(() => {
    if (eq.ready && shown) untrack(() => eq.seen());
  });

  // (Profiles' Edit in Make an EQ)
  $effect(() => {
    if (!eq.ready || shell.goal?.screen !== "eq") return;
    const profile = untrack(() => shell.takeGoal("eq"))?.profile;
    if (profile) untrack(() => eq.editProfile(profile));
  });

  // (This PC is searched once the page has been seen: a frame after it is drawn)
  let searched = false;
  $effect(() => {
    if (!eq.ready || !shown || searched) return;
    const next = requestAnimationFrame(() => {
      searched = true;
      call("lib_scan", { settings: eq.settings }).catch((e: unknown) => fault("Couldn't search This PC", e));
    });
    return () => cancelAnimationFrame(next);
  });
</script>

<div class="make-eq">
  <GraphColumn {eq} {parts} />
  <aside class="panel" aria-label="EQ">
    <div class="tabs-row">
      <Segmented wide items={TABS} bind:value={() => eq.front, (pane) => (eq.pane = pane)} name="Make an EQ" data-guide="pane" />
    </div>
    <div hidden={eq.front !== "choose"}><Choose {eq} {parts} /></div>
    <div hidden={eq.front !== "result"} data-guide="your-result">
      <Slot {eq} part={parts?.result} title="Your result" />
      <Slot {eq} part={parts?.compare} title="Your EQs to compare" />
    </div>
  </aside>
  {#if eq.curves || eq.shown}
    <section class="listen" aria-label="Listen" data-guide="listen">
      {#if parts?.listen}
        <Slot {eq} part={parts.listen} title="Listen" />
      {:else}
        <h2>Listen</h2>
      {/if}
    </section>
  {/if}
</div>
<Slot {eq} part={parts?.floating} title="The graph while you edit" />
<Slot {eq} part={parts?.guide} title="Guide" />
<Dialog
  open={replacing.question !== null}
  danger
  title={replacing.question?.title ?? ""}
  verb="Yes"
  cancel="No"
  onverb={() => replacing.question?.answer(true)}
  oncancel={() => replacing.question?.answer(false)}
>
  <p>{replacing.question?.words}</p>
</Dialog>

<style>
  .make-eq {
    display: grid;
    height: 100%;
    overflow: hidden;
    grid-template:
      "stage panel" minmax(0, 1fr)
      "listen listen" auto / minmax(0, 1fr) var(--panel);
  }
  .panel {
    grid-area: panel;
    min-width: 0;
    padding: 14px 18px 18px;
    overflow: hidden auto;
    border-left: 1px solid var(--line);
    scrollbar-width: thin;
    scrollbar-color: var(--scroll) transparent;
  }
  .tabs-row {
    margin-bottom: 18px;
  }
  .listen {
    grid-area: listen;
    min-width: 0;
    border-top: 1px solid var(--line);
  }
  h2 {
    display: flex;
    align-items: center;
    height: 60px;
    padding: 0 24px;
    font-size: 15px;
    font-weight: 600;
  }
  @media (max-width: 1099px) {
    .make-eq {
      grid-template-columns: minmax(0, 1fr) 300px;
    }
  }
</style>
