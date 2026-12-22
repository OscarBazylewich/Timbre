<!-- The main window (SH-WN): the top bar, the banner and the compare bar, and one screen at a time (screens.ts says
     where each is and what it gets). Drawn once the app's state is in, so the window shows whole; with only its top
     bar when the state can't be had (what went wrong is said where the screen would be) or is long in coming, so the
     window can always be moved and closed. -->
<script lang="ts">
  import { invoke, isTauri } from "@tauri-apps/api/core";
  import { onMount } from "svelte";
  import { boxes } from "./boxes.svelte";
  import Bars from "./Bars.svelte";
  import MessageBox from "./MessageBox.svelte";
  import { screenCode } from "./screens";
  import { openSetUp } from "./settings/setup";
  import { notOpened, Shell } from "./shell.svelte";
  import Slot from "./Slot.svelte";
  import TopBar from "./TopBar.svelte";

  let { shell = new Shell(), code = screenCode }: { shell?: Shell; code?: typeof screenCode } = $props();
  let maximized = $state(false);

  // (Maximize becomes Restore: every way to maximize or restore a window changes its size)
  const follow = async () => {
    if (isTauri()) maximized = await invoke<boolean>("plugin:window|is_maximized", { label: "main" });
  };

  onMount(() => {
    shell.onSetUp(() => void openSetUp(shell));
    const stop = shell.start();
    void follow();
    window.addEventListener("resize", follow);
    return () => {
      window.removeEventListener("resize", follow);
      stop();
      boxes.clear();
    };
  });
</script>

{#if shell.loaded || shell.error !== null || shell.late}
  <div class="window">
    <TopBar
      screen={shell.screen}
      {maximized}
      onscreen={(s) => shell.show(s)}
      onguide={() => shell.startGuide()}
    />
    {#if shell.loaded}<Bars {shell} />{/if}
    <main class="screens">
      {#if shell.loaded}
        {#each shell.made as screen (screen)}<Slot {shell} {screen} {code} />{/each}
      {:else if shell.error !== null}
        <p class="middle muted" role="alert">{notOpened("AutoEQ Studio", shell.error, shell.log)}</p>
      {/if}
    </main>
  </div>
  {#if boxes.shown}
    {#key boxes.shown}
      <MessageBox title={boxes.shown.title} words={boxes.shown.words} onok={() => boxes.closed()} />
    {/key}
  {/if}
{/if}

<style>
  .window {
    display: flex;
    flex-direction: column;
    height: 100%;
  }
  .screens {
    position: relative;
    flex: 1;
    min-height: 0;
  }
  /* (words in the place of a screen: here, and in Slot.svelte) */
  .screens :global(.middle) {
    position: absolute;
    inset: 0;
    display: grid;
    place-items: center;
    padding: 0 var(--page-pad);
    text-align: center;
    white-space: pre-line;
    overflow-wrap: anywhere;
  }
  /* (demo I's screen: its space round it, scrolling up and down) */
  .screens :global(.screen) {
    height: 100%;
    padding: 15px var(--page-pad) var(--page-pad);
    overflow: hidden auto;
  }
</style>
