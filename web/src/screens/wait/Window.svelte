<!-- "Image from the website" (demo J's small dialogs): what to do in the browser while the app waits for a picture of
     the graph, on the clipboard or in Downloads. The words and the watching are Rust's (wait.rs). The window goes with
     the picture, the time limit, Cancel, Esc or its title bar's X. -->
<script lang="ts">
  import { emit } from "@tauri-apps/api/event";
  import { onMount, tick } from "svelte";
  import { call, connected } from "../../lib/api/call";
  import { studioError } from "../../lib/api/errors";
  import { on } from "../../lib/api/events";
  import type { WaitWindow } from "../../lib/api/types/WaitWindow.gen";
  import Button from "../../lib/ui/Button.svelte";
  import { enterPresses } from "../../lib/ui/enter";
  import { tip } from "../../lib/ui/tooltip";

  let words = $state.raw<WaitWindow | null>(null);
  /** Why there is no picture yet: "No image on clipboard…". */
  let note = $state("");
  let main = $state<HTMLElement>();
  let foot = $state<HTMLElement>();
  let paste = $state<HTMLButtonElement>();

  // (the folder is cut in its middle: its last characters always show)
  const TAIL = 18;
  const path = $derived([...(words?.folder ?? "")]);

  const close = () => void call("win_close", {}).catch(() => {});

  function cancel() {
    call("wait_cancel", {}).catch(() => {});
    close();
  }

  async function pasteNow() {
    note = "";
    try {
      await call("wait_paste", {});
    } catch (e) {
      note = studioError(e, "wait_paste").words;
    }
  }

  function keydown(e: KeyboardEvent) {
    if (e.key === "Escape" && !e.defaultPrevented) {
      e.preventDefault();
      cancel();
    } else if (e.ctrlKey && !e.altKey && !e.shiftKey && (e.key.toLowerCase() === "v" || e.code === "KeyV")) {
      e.preventDefault();
      if (!e.repeat) void pasteNow();
    }
  }

  /** The window as high as its words need (commands\wait.rs makes it so). */
  function tellHeight() {
    if (!main || !foot || !connected()) return;
    emit("wait-height", Math.ceil(main.scrollHeight + foot.offsetHeight)).catch(() => {});
  }

  $effect(() => {
    void [words, note];
    void tick().then(tellHeight);
  });

  // (another width or a scale of Windows can give the words more lines)
  $effect(() => {
    if (!main || typeof ResizeObserver === "undefined") return;
    const watch = new ResizeObserver(tellHeight);
    watch.observe(main);
    return () => watch.disconnect();
  });

  onMount(() => {
    const stop = on("wait", close);
    // (the window shows with its first words: in another font they can have a line less, and the window then grew
    // under your eyes, no longer in the middle of its owner)
    const font = Promise.all([400, 500, 600].map((w) => document.fonts?.load(`${w} 13px Poppins`))).catch(() => {});
    call("win_args")
      .then(async (args) => {
        await font;
        words = args as unknown as WaitWindow;
        await tick();
        paste?.focus({ preventScroll: true });
      })
      .catch((e) => (note = studioError(e, "win_args").words));
    return stop;
  });
</script>

<svelte:window onkeydown={keydown} />

{#if words || note}
  <div
    class="wait"
    role="dialog"
    aria-label={words?.title}
    aria-describedby={words ? "wait-words" : undefined}
    use:enterPresses={() => paste}
  >
    <main>
      <div class="words" bind:this={main}>
        {#if words}
          <!-- (each line with its end mark, as a screen reader needs them) -->
          <span id="wait-words" hidden>{words.description}</span>
          <h1 use:tip={words.name_tip ?? ""}>{words.heading}</h1>
          <p use:tip={words.site_tip ?? ""}>{words.intro}</p>
          <ol>
            {#each words.steps as step, i (i)}<li>{step}</li>{/each}
          </ol>
          {#if words.target_note}<p>{words.target_note}</p>{/if}
          <div class="muted small">
            <p>{words.watches}</p>
            {#if words.folder}
              <p class="path" use:tip={words.folder}>
                <span class="head">{path.slice(0, -TAIL).join("")}</span><span>{path.slice(-TAIL).join("")}</span>
              </p>
            {/if}
          </div>
        {/if}
        {#if note}<p class="note" role="alert">{note}</p>{/if}
      </div>
    </main>
    <footer class="win-foot" bind:this={foot}>
      <span class="grow"></span>
      <!-- (Tab goes to Paste the image first: it is Enter's) -->
      <span class="buttons">
        <Button kind="accent" bind:el={paste} data-guide="wait-paste" data-help="#pw-paste" onclick={pasteNow}
          >Paste the image</Button
        >
        <Button data-guide="wait-cancel" onclick={cancel}>Cancel</Button>
      </span>
    </footer>
  </div>
{/if}

<style>
  .wait {
    display: flex;
    flex-direction: column;
    height: 100%;
  }
  main {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
  }
  .words {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 24px 24px 20px;
  }
  .words p,
  .words li,
  h1 {
    overflow-wrap: anywhere;
    white-space: pre-line;
  }
  h1 {
    margin: 0;
    font-size: 15px;
    font-weight: 600;
    line-height: 21px;
  }
  ol {
    display: flex;
    flex-direction: column;
    gap: 6px;
    margin: 0;
    padding-left: 20px;
  }
  .words .path {
    display: flex;
    white-space: pre;
  }
  .path .head {
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .path span {
    flex: 0 1 auto;
  }
  .path span:last-child {
    flex: none;
  }
  .buttons {
    display: flex;
    flex-direction: row-reverse;
    gap: 8px;
  }
</style>
