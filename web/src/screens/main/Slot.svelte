<!-- One screen of the main window: its code loaded as it is made, then the screen in the whole area under the bars,
     behind the others when another shows. Make an EQ shows "Opening Make an EQ…" until it says it is ready. A screen
     that can't open says why, where it would be. -->
<script lang="ts">
  import type { Component } from "svelte";
  import type { Screen } from "../../lib/api/types/Screen.gen";
  import { screenCode, type ScreenProps } from "./screens";
  import { notOpened, type Shell } from "./shell.svelte";

  interface Props {
    shell: Shell;
    screen: Screen;
    code?: typeof screenCode;
  }
  let { shell, screen, code = screenCode }: Props = $props();
  const shown = $derived(shell.screen === screen);
  const error = $derived(shell.errors[screen]);
  const opening = $derived(screen === "eq" && shell.eq === "opening");
  let Made = $state.raw<Component<ScreenProps> | null>();

  $effect(() => {
    let live = true;
    code(screen).then(
      (c) => {
        if (!live) return;
        Made = c;
        // (development only: nothing waits for a screen that isn't built)
        if (!c && screen === "eq") shell.eq = "failed";
      },
      (e: unknown) => {
        if (live) shell.failed(screen, e);
      },
    );
    return () => {
      live = false;
    };
  });
</script>

<div
  class="slot"
  role="tabpanel"
  aria-label={shell.name(screen)}
  data-screen={screen}
  hidden={!shown}
>
  {#if error !== undefined}
    <p class="middle muted" role="alert">{notOpened(shell.name(screen), error, shell.log)}</p>
  {:else}
    {#if Made}
      <svelte:boundary onerror={(e) => shell.failed(screen, e)}>
        <div class="box" class:unseen={opening} inert={opening}><Made {shell} {shown} /></div>
        {#snippet failed()}{/snippet}
      </svelte:boundary>
    {:else if Made === null}
      <p class="middle muted">The screen "{shell.name(screen)}" isn't built yet.</p>
    {/if}
    {#if opening}<p class="middle muted">Opening Make an EQ…</p>{/if}
  {/if}
</div>

<style>
  .slot {
    position: relative;
    height: 100%;
    min-height: 0;
  }
  .slot[hidden] {
    display: none;
  }
  .box {
    height: 100%;
  }
  .unseen {
    visibility: hidden;
  }
  .middle {
    position: absolute;
    inset: 0;
    display: grid;
    place-items: center;
    padding: 0 var(--page-pad);
    text-align: center;
    white-space: pre-line;
    overflow-wrap: anywhere;
  }
</style>
