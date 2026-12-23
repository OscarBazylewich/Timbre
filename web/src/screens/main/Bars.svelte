<!-- What shows over the screens: the banner (Equalizer APO missing, its folder that can't be written, not linked to
     AutoEQ Studio, or not on the device that plays), as Windows 11's warning bar with its plain button; and, on every
     screen, the compare bar while a device's EQ is off for now, with its way back. The window's smallest height grows
     with them (win_bars), so a screen keeps its room under them (SH-WN-01). -->
<script lang="ts" module>
  /** The window's smallest width (rust\app\src\rules.rs): there the bars' words take the most lines. */
  export const SMALLEST_WIDTH = 680;
</script>

<script lang="ts">
  import { untrack } from "svelte";
  import { call } from "../../lib/api";
  import { Button, Icon, type IconName } from "../../lib/ui";
  import { fault } from "../../lib/api/faults";
  import { focusBeside } from "../../lib/ui/focus-back";
  import { newestLast } from "./newest";
  import type { Shell } from "./shell.svelte";

  let { shell }: { shell: Shell } = $props();
  const banner = $derived(shell.banner);
  const compare = $derived(shell.app.compare);
  const icon = $derived<IconName>(
    banner?.action === "download" ? "download" : banner?.action === "folder" ? "folder" : "tools",
  );
  let bars = $state<HTMLElement>();
  const tell = newestLast<number>(
    (h: number) => call("win_bars", { h }).catch((e: unknown) => fault("Couldn't make room for the bars", e)),
    0,
  );

  /** A bar that goes with the focus (Enable it again) gives it to the other bar's button, else to the tab over it. */
  const beside = () =>
    bars?.querySelector("button") ?? document.querySelector<HTMLElement>("[data-guide='screens'] [aria-selected='true']");
  $effect.pre(() => {
    void [banner, compare];
    untrack(() => focusBeside(bars, beside));
  });

  // (measured at the window's smallest width, whatever its width is: a drag of the window's side changes nothing. The
  // width is put back before anything is drawn)
  function high(el: HTMLElement): number {
    el.style.width = `${SMALLEST_WIDTH}px`;
    const h = el.offsetHeight;
    el.style.width = "";
    return h;
  }

  $effect(() => {
    void [banner?.words, banner?.button, compare?.words];
    const measure = () => tell(bars ? high(bars) : 0);
    measure();
    // (once more with the app's font, which the first measure asks for: the font before it is narrower)
    void document.fonts?.ready.then(measure);
  });
</script>

{#if banner || compare}
  <div class="bars" bind:this={bars}>
    {#if banner}
      <div class="infobar" data-bar="banner">
        <Icon name="warning" said="Warning" />
        <p>{banner.words}</p>
        <Button {icon} data-guide="banner-action" onclick={() => shell.bannerAction()}>{banner.button}</Button>
      </div>
    {/if}
    {#if compare}
      <div class="infobar compare" data-bar="compare">
        <Icon name="eq" />
        <p><strong>{compare.title}</strong><br /><span class="ink2">{compare.words}</span></p>
        <Button icon="undo" data-guide="compare-back" onclick={() => shell.compareBack()}>{compare.button}</Button>
      </div>
    {/if}
  </div>
{/if}

<style>
  .bars {
    display: grid;
    gap: 10px;
    padding: 12px var(--page-pad) 0;
  }
  p {
    min-width: 0;
    overflow-wrap: anywhere;
  }
  strong {
    font-weight: 600;
  }
  .compare {
    background: var(--subtle);
  }
  .compare > :global(svg.i) {
    color: var(--accent-text);
  }
</style>
