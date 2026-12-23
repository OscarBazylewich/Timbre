<!-- Listen (demo I's bar): Play, the versions with the keys 1 to 9, the sound, its volume, Same level and the blind test.
     One line when there is room for it, else the sound's controls on a second one; the tone's row, your file's and the
     blind test's pick under them. -->
<script lang="ts">
  import { onMount, untrack } from "svelte";
  import { call } from "../../../lib/api";
  import { fault } from "../../../lib/api/faults";
  import type { DeviceEq } from "../../../lib/api/types/DeviceEq.gen";
  import { anyPopupOpen, Button, Check, Icon, isTyping, LongSelect, sortItems, tip } from "../../../lib/ui";
  import { focusBeside } from "../../../lib/ui/focus-back";
  import { redraws } from "../../main/devices/redraws";
  import { words, type MakeEq } from "../layout/eq.svelte";
  import Blind from "./Blind.svelte";
  import { listenOf } from "./listen.svelte";
  import Slide from "./Slide.svelte";
  import { SOUNDS, type Source } from "./sound.svelte";
  import Tone from "./Tone.svelte";
  import VersionRow from "./VersionRow.svelte";

  let { eq }: { eq: MakeEq } = $props();
  const listen = untrack(() => listenOf(eq));
  const { sound, versions } = listen;
  const sounds = sortItems(SOUNDS).map(({ value, text }) => ({ key: value, words: text }));

  let row = $state<VersionRow>();
  let bar = $state<HTMLElement>();
  let line = $state<HTMLElement>();
  let warning = $state<HTMLElement>();
  let playButton = $state<HTMLButtonElement>();

  // ---------------------------------------------------------------- what the page does, in Rust and on the graph

  $effect(() => {
    void versions.keys;
    untrack(() => versions.changed());
  });
  $effect(() => listen.follow());
  $effect(() => {
    if (!eq.shows("hide_names")) untrack(() => versions.endBlind());
  });
  $effect(() => {
    eq.marker = sound.marker;
  });

  /** The levels of an edited EQ, once its edit rests: they are only the tooltips'. */
  const LEVELS_MS = 200;
  $effect(() => {
    if (!eq.shown?.filters) return;
    const again = setTimeout(() => listen.versionsAgain(), LEVELS_MS);
    return () => clearTimeout(again);
  });

  /** The playing device has an EQ of its own on: it is heard too. */
  let device = $state.raw<DeviceEq | null>(null);
  let asked = 0;
  async function askDevice(): Promise<void> {
    const mine = ++asked;
    try {
      const found = await call("audio_device_eq");
      if (mine === asked) device = found;
    } catch (e) {
      fault("Couldn't look for the playing device's EQ", e);
    }
  }
  $effect.pre(() => {
    void device;
    untrack(() => focusBeside(warning, () => playButton));
  });
  /** Off for now: the window's bar says it, with the way back (Enable it again). */
  async function disable({ key }: DeviceEq): Promise<void> {
    try {
      await call("sw_compare_off", { key });
    } catch (e) {
      eq.say(words(e));
    }
    await askDevice();
  }

  function keys(e: KeyboardEvent): void {
    if (!/^[1-9]$/.test(e.key) || e.ctrlKey || e.altKey || e.metaKey || e.repeat || e.defaultPrevented) return;
    if (eq.shell.screen !== "eq" || !eq.ready || anyPopupOpen() || isTyping(document.activeElement)) return;
    if (row?.chooseNumber(Number(e.key))) e.preventDefault();
  }

  onMount(() => {
    const ends = [sound.hear(), listen.keep(), redraws(() => void askDevice()).stop];
    void askDevice();
    return () => {
      sound.stop(); // (nothing left to listen to)
      eq.marker = null;
      ends.forEach((end) => end());
    };
  });

  // ---------------------------------------------------------------- one line or two

  let two = $state(false);
  function fit(): void {
    if (!line) return;
    // (measured as one line: what is wider than the bar goes on two)
    line.classList.remove("two");
    const wide = line.scrollWidth > line.clientWidth;
    line.classList.toggle("two", wide);
    two = wide;
  }
  $effect(() => {
    if (!bar || typeof ResizeObserver === "undefined") return;
    let width = 0;
    const watch = new ResizeObserver(([{ contentRect }]) => {
      if (contentRect.width !== width) fit();
      width = contentRect.width;
    });
    watch.observe(bar);
    return () => watch.disconnect();
  });
  $effect(() => {
    void [versions.row, versions.seen.order, versions.seen.revealed, eq.shows("hide_names"), more];
    untrack(fit);
  });

  /** With one version only: how to get a second. */
  const more = $derived(
    versions.all.length < 2 ? "To compare versions, calculate an EQ or add EQs to compare." : "",
  );
  const playing = $derived(eq.guided?.playing ?? sound.playing);
  const play = $derived(sound.making ? "In progress…" : playing ? "Stop" : "Play");
</script>

<svelte:window onkeydown={keys} />

<div class="bar" bind:this={bar} data-foot>
  {#if device}
    <div class="infobar" bind:this={warning}>
      <Icon name="warning" said="Warning" />
      <p>{device.words}</p>
      <Button icon="power" data-guide="listen-device-eq-off" onclick={() => device && void disable(device)}>Disable it</Button>
    </div>
  {/if}
  <div class={["bar-row", two && "two"]} bind:this={line}>
    <div class="half">
      <div class="bar-title">
        <!-- (its measurement in the tooltip: the graph's title over it shows the name already) -->
        <h2 use:tip={eq.curves ? `Listen with ${eq.curves.name}.` : ""}>Listen</h2>
        {#if more}<p class="muted">{more}</p>{/if}
      </div>
      <div class="bar-main">
        <Button
          bind:el={playButton}
          kind="accent"
          class="play"
          icon={sound.making ? undefined : playing ? "stop" : "play"}
          data-guide="listen-play"
          onclick={() => sound.toggle()}
        >
          {play}
        </Button>
        <VersionRow bind:this={row} {listen} />
      </div>
    </div>
    <div class="half">
      <div class="bar-sound">
        <span class="with">
          <span class="label">Sound</span>
          <LongSelect
            choices={sounds}
            value={sound.source}
            name="Sound"
            onchoose={(source) => sound.setSource(source as Source)}
            data-guide="listen-sound"
            data-help="#snd-src"
          />
        </span>
        <span class="with">
          <span class="label">Volume</span>
          <Slide
            name="Volume"
            min={-60}
            max={0}
            value={sound.volume}
            text={`${sound.volume} dB`}
            onslide={(db) => sound.setVolume(db)}
            onkeep={() => sound.save({ vol: sound.volume })}
            data-guide="listen-volume"
            data-help="#snd-vol"
          />
          <span class="db">{sound.volume} dB</span>
        </span>
        <Check
          text="Same level"
          tooltip="Matches loudness across versions"
          checked={sound.sameLevel}
          onchange={(e) => sound.setSameLevel(e.currentTarget.checked)}
          data-guide="listen-same-level"
          data-help="#snd-lm"
        />
      </div>
      <div class="bar-end">
        {#if eq.shows("hide_names")}<Blind {listen} />{/if}
      </div>
    </div>
  </div>
  {#if sound.source === "tone"}
    <div class="under"><Tone {eq} {sound} /></div>
  {:else if sound.source === "file"}
    <div class="under file">
      <Button icon="open" data-guide="listen-file" onclick={() => void sound.selectFile()}>Select a file</Button>
      <span class="muted" role="status">{sound.line}</span>
    </div>
  {/if}
  {#if versions.seen.said}<p class="under said" role="status">{versions.seen.said}</p>{/if}
</div>

<style>
  .bar {
    max-height: 55vh;
    padding: 0 24px;
    overflow: hidden auto;
    scrollbar-width: thin;
    scrollbar-color: var(--scroll) transparent;
  }
  .infobar {
    width: fit-content;
    max-width: 100%;
    min-height: 34px;
    margin-top: 8px;
    padding: 4px 4px 4px 12px;
    font-size: 12px;
  }
  .infobar > :global(.btn) {
    height: 26px;
    font-size: 12px;
  }
  .bar-row {
    display: flex;
    align-items: center;
    gap: 20px;
    min-height: 60px;
    padding: 8px 0;
  }
  h2 {
    font-size: 15px;
    font-weight: 600;
  }
  .bar-title {
    flex: 1 1 0;
    min-width: max-content;
  }
  .bar-title > p {
    width: 220px;
    font-size: 12px;
    line-height: 16px;
  }
  .bar-main {
    display: flex;
    flex: none;
    align-items: center;
    gap: 8px;
  }
  .bar-row:not(.two) .bar-main > :global(.versions) {
    flex-wrap: nowrap;
  }
  .bar-main > :global(.play) {
    flex: none;
    width: 118px;
    height: 36px;
    border-radius: 18px;
  }
  .bar-sound {
    display: flex;
    flex: none;
    align-items: center;
    gap: 14px;
  }
  .bar-sound :global(.check) {
    flex: none;
    white-space: nowrap;
  }
  .with {
    display: inline-flex;
    align-items: center;
    gap: 8px;
  }
  .with > :global(.combo) {
    width: 170px;
    background: none;
  }
  .with > :global(.combo:hover) {
    background: var(--field-hover);
  }
  .with > :global(.slider) {
    width: 110px;
  }
  .label,
  .db {
    color: var(--ink2);
  }
  .db {
    width: 42px;
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }
  .bar-end {
    display: flex;
    flex: 1 0 max-content;
    justify-content: flex-end;
  }
  .half {
    display: contents;
  }
  .bar-row.two {
    flex-direction: column;
    align-items: stretch;
    gap: 8px;
  }
  .two > .half {
    display: flex;
    align-items: center;
    gap: 8px 16px;
  }
  .two > .half:last-child {
    flex-wrap: wrap;
  }
  .two .bar-title {
    flex: none;
  }
  .two .bar-main {
    flex: 1 1 0;
    min-width: 0;
  }
  .under {
    padding-bottom: 12px;
  }
  .file {
    display: flex;
    align-items: center;
    gap: 12px;
  }
  .file > span {
    min-width: 0;
    overflow-wrap: anywhere;
  }
  .said {
    overflow-wrap: anywhere;
  }
  /* (where there is room for the longest sound's name) */
  @media (min-width: 1400px) {
    .with > :global(.combo) {
      width: 220px;
    }
  }
  @media (min-width: 800px) {
    .two .with > :global(.combo) {
      width: 220px;
    }
  }
  @media (max-width: 1180px) {
    .bar {
      padding: 0 16px;
    }
    .bar-row {
      gap: 12px;
    }
    .bar-sound {
      gap: 12px;
    }
    .bar-row:not(.two) :global(.combo) {
      width: 140px;
    }
    .with > :global(.slider) {
      width: 80px;
    }
  }
</style>
