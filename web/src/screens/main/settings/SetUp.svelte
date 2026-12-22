<!-- "Add AutoEQ Studio to Equalizer APO", demo J: config.txt's lines that are on (they can be turned off), the EQ files
     it uses (they can be added as profiles), and EQ Switcher, which AutoEQ Studio takes over from. A part shows only
     when there is something in it. An error is said in a box over it, and it stays open. -->
<script lang="ts">
  import { call } from "../../../lib/api";
  import type { SetupInfo } from "../../../lib/api/types/SetupInfo.gen";
  import { Button, Check } from "../../../lib/ui";
  import { boxes } from "../boxes.svelte";
  import { wordsOf, type Shell } from "../shell.svelte";
  import Frame from "./Frame.svelte";
  import { ADD } from "./setup";

  let { shell, info, done }: { shell: Shell; info: SetupInfo; done: (added: boolean) => void } = $props();
  let go = $state<HTMLButtonElement>();
  let busy = $state(false);
  let turnOff = $state(true);
  let autostartOff = $state(true);
  let quit = $state(true);
  let left = $state.raw<readonly string[]>([]);

  const switcher = $derived(info.eq_switcher_note !== null || info.eq_switcher_autostart || info.eq_switcher_running);
  // (Profiles' button is named without "…" here)
  const note = $derived(info.eq_switcher_note?.replace("Import EQ files…", "Import EQ files") ?? "");
  // (a line left on keeps its EQ on by itself: no profile becomes the active EQ in its place)
  const playing = $derived(turnOff ? info.playing_note : null);

  async function add() {
    busy = true;
    try {
      const { words } = await call("apo_add", {
        turn_off: turnOff,
        files: info.files.map((f) => f.path).filter((p) => !left.includes(p)),
        eq_switcher_autostart_off: info.eq_switcher_autostart && autostartOff,
        eq_switcher_quit: info.eq_switcher_running && quit,
      });
      await shell.refresh();
      if (words) boxes.say(words, ADD);
      done(true);
    } catch (e) {
      boxes.say(wordsOf(e), ADD);
      busy = false;
    }
  }
</script>

<Frame
  title="Add AutoEQ Studio to Equalizer APO"
  guide="setup"
  width={520}
  {busy}
  main={() => go}
  onclose={() => done(false)}
>
  <p>
    Adds one line to APO's config.txt to load your active EQ for each device. A backup (config.txt.autoeq-studio-backup)
    is saved first.
  </p>
  {#if info.others.length}
    <section>
      <h3 class="strong">Lines in config.txt</h3>
      <p class="ink2">Enabled lines in config.txt (these apply to all devices alongside each device's EQ):</p>
      <ul class="code" aria-label="Enabled lines in config.txt">
        {#each info.others as line, i (i)}<li>{line}</li>{/each}
      </ul>
      <Check
        bind:checked={turnOff}
        disabled={busy}
        text="Disable them (they stay in config.txt with # at the start, until you remove AutoEQ Studio from APO)"
        data-guide="setup-disable"
      />
    </section>
  {/if}
  {#if info.files.length}
    <section>
      <h3 class="strong">EQ files</h3>
      <p class="ink2">
        EQ files referenced in config.txt (enabled or disabled). Selected files will be added as profiles:
      </p>
      <div class="files" role="group" aria-label="EQ files to add as profiles">
        {#each info.files as { path, name }, i (path)}
          <Check
            text={name}
            disabled={busy}
            bind:checked={() => !left.includes(path), (on) => (left = on ? left.filter((p) => p !== path) : [...left, path])}
            data-guide={`setup-file-${i + 1}`}
          />
        {/each}
      </div>
      {#if playing}<p class="ink2">{playing}</p>{/if}
    </section>
  {:else if playing}
    <p class="ink2">{playing}</p>
  {/if}
  {#if switcher}
    <section>
      <h3 class="strong">EQ Switcher</h3>
      {#if note}<p class="ink2">{note}</p>{/if}
      {#if info.eq_switcher_autostart}
        <Check
          bind:checked={autostartOff}
          disabled={busy}
          text="Disable “Start with Windows” in EQ Switcher (AutoEQ Studio does this task)"
          data-guide="setup-switcher-autostart"
        />
      {/if}
      {#if info.eq_switcher_running}
        <Check
          bind:checked={quit}
          disabled={busy}
          text="Close EQ Switcher (it is open, and two apps that change EQs can cause problems)"
          data-guide="setup-switcher-quit"
        />
      {/if}
    </section>
  {/if}
  {#snippet foot()}
    <Button data-guide="setup-cancel" disabled={busy} onclick={() => done(false)}>Cancel</Button>
    <Button kind="accent" bind:el={go} data-guide="setup-add" disabled={busy} onclick={add}>Add to APO</Button>
  {/snippet}
</Frame>

<style>
  section {
    display: flex;
    flex-direction: column;
    gap: 8px;
    margin-top: 8px;
  }
  p {
    overflow-wrap: anywhere;
  }
  .code {
    flex: none;
    margin: 0;
    max-height: 74px;
    overflow-y: auto;
    padding: 8px 12px;
    border-radius: 8px;
    background: var(--field);
    color: var(--ink2);
    font: 12px/1.6 Consolas, monospace;
    list-style: none;
    overflow-wrap: anywhere;
    white-space: pre-wrap;
  }
  .files {
    flex: none;
    display: flex;
    flex-direction: column;
    max-height: 135px;
    overflow-y: auto;
  }
  .files > :global(.check) {
    flex: none;
    min-height: 30px;
  }
  @media (forced-colors: active) {
    .code {
      border: 1px solid CanvasText;
    }
  }
</style>
