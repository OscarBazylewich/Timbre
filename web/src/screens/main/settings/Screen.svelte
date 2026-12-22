<!-- Settings (SH-SE), demo I's one column: AutoEQ Studio's own settings, the hotkeys, Equalizer APO, your files and
     their backup. Everything applies at once; what the page shows is what the app has. -->
<script lang="ts">
  import { tick } from "svelte";
  import { call } from "../../../lib/api";
  import { helpOf } from "../../../lib/help";
  import { Button, Check, Icon, Select } from "../../../lib/ui";
  import { boxes } from "../boxes.svelte";
  import type { ScreenProps } from "../screens";
  import { wordsOf } from "../shell.svelte";
  import { loadBackup, saveBackup } from "./backups";
  import { MODES, choose, featuresOf } from "./features.svelte";
  import FeaturesBox from "./FeaturesBox.svelte";
  import { changeFolder } from "./folder";
  import { frames } from "./frames.svelte";
  import KeyBox from "./KeyBox.svelte";
  import { Pending } from "./pending.svelte";
  import { openSetUp } from "./setup";
  import { question, Talk, told } from "./talk.svelte";

  let { shell }: ScreenProps = $props();
  const app = $derived(shell.app);
  const apo = $derived(shell.app.apo);
  let selecting = $state(false);

  // ---------------------------------------------------------------- the tick boxes

  const TICKS = {
    autostart: async (on: boolean) => {
      const { error } = await call("app_set_autostart", { on });
      if (error) boxes.say(error, "Start with Windows");
    },
    notify: (on: boolean) => call("app_set_notify", { on }),
    offline: (on: boolean) => call("app_set_offline", { on }),
    onoff_matched: (on: boolean) => call("sw_set_matched", { which: "onoff", on }),
    profiles_matched: (on: boolean) => call("sw_set_matched", { which: "profiles", on }),
  } satisfies Record<string, (on: boolean) => Promise<unknown>>;
  type Tick = keyof typeof TICKS;
  const pending: Record<Tick, Pending<boolean>> = {
    autostart: new Pending(),
    notify: new Pending(),
    offline: new Pending(),
    onoff_matched: new Pending(),
    profiles_matched: new Pending(),
  };
  const on = (k: Tick) => pending[k].now ?? app[k];
  const put = (k: Tick, v: boolean) =>
    void pending[k].set(
      v,
      () => TICKS[k](v).catch((e: unknown) => shell.say(wordsOf(e))),
      () => shell.refresh(),
    );

  async function setKey(which: "next" | "onoff", text: string) {
    await call("app_set_hotkey", { which, text }).catch((e: unknown) => shell.say(wordsOf(e)));
    await shell.refresh();
  }

  // ---------------------------------------------------------------- Equalizer APO

  const REMOVE = "Remove AutoEQ Studio from APO";
  let addEl = $state<HTMLButtonElement>();
  let removeEl = $state<HTMLButtonElement>();
  let coming = $state<"add" | "remove" | null>(null);

  // The button that comes (Add or Remove) takes the focus of the one that goes, in sight: else the focus would go to
  // the page. The one that goes had it as its dialog opened, or as config.txt changed under it.
  $effect.pre(() => {
    const gone = apo.linked ? addEl : removeEl;
    if (gone && document.activeElement === gone) coming = apo.linked ? "remove" : "add";
  });
  $effect(() => {
    if (!coming || frames.open || boxes.shown) return;
    const came = coming === "add" ? addEl : removeEl;
    if (!came) return;
    coming = null;
    void tick().then(() => {
      // (focus() alone brings a button that is out of sight to the middle of the screen)
      came.focus({ preventScroll: true });
      came.scrollIntoView?.({ block: "nearest" });
    });
  });

  async function setUp() {
    if (await openSetUp(shell)) coming = "remove";
  }

  async function remove() {
    const talk = new Talk();
    const asked =
      "Remove AutoEQ Studio from Equalizer APO?\n\nThis removes its line from config.txt and re-enables any lines it " +
      "disabled. Your profiles are kept.";
    if ((await talk.say(question(REMOVE, asked))) === "yes") {
      try {
        await call("apo_remove");
        await shell.refresh();
        coming = "add";
      } catch (e) {
        await talk.say(told(REMOVE, wordsOf(e)));
      }
    }
    talk.close();
  }

  /** Something opened outside AutoEQ Studio; what went wrong is said in a box. */
  function opens(done: Promise<unknown>, title: string) {
    done.catch((e: unknown) => boxes.say(wordsOf(e), title));
  }

  $effect(() => shell.onSetUp(() => void openSetUp(shell)));

  // ---------------------------------------------------------------- one dialog of Windows' at a time

  let picking = false;
  async function once(what: () => Promise<void>) {
    if (picking) return;
    picking = true;
    try {
      await what();
    } catch (e) {
      shell.say(wordsOf(e));
    } finally {
      picking = false;
    }
  }
</script>

<div class="screen">
  <div class="column">
    <section aria-labelledby="set-app">
      <h2 id="set-app" class="card-title">AutoEQ Studio</h2>
      <Check
        text="Start with Windows (in the tray)"
        bind:checked={() => on("autostart"), (v) => put("autostart", v)}
        data-guide="start-with-windows"
      />
      <Check
        text="Show a notification when the EQ changes"
        bind:checked={() => on("notify"), (v) => put("notify", v)}
        data-guide="notify"
      />
      <Check
        text="Offline: use only the data on this PC"
        bind:checked={() => on("offline"), (v) => put("offline", v)}
        tooltip={helpOf("#offline").line}
        data-guide="offline"
        data-help="#offline"
      />
      <div class="set-row">
        <span class="ink2" aria-hidden="true">Features</span>
        <div class="row">
          <Select
            items={MODES}
            sort
            name="Features"
            width={124}
            value={featuresOf(shell).mode}
            onchoose={(mode) => choose(shell, mode)}
            tooltip={helpOf("#features").line}
            data-guide="features"
            data-help="#features"
          />
          <Button
            tooltip={helpOf("#features-select").line}
            data-guide="features-select"
            data-help="#features-select"
            onclick={() => (selecting = true)}>Select features</Button
          >
        </div>
      </div>
      <p class="ink2">{app.version}</p>
    </section>

    <section aria-labelledby="set-keys">
      <h2 id="set-keys" class="card-title">Hotkeys</h2>
      <div class="set-row">
        <span class="ink2" aria-hidden="true">Next EQ of the active device</span>
        <KeyBox
          value={app.hotkey}
          name="Next EQ of the active device"
          tooltip={helpOf("#hotkey").line}
          onkey={(text) => setKey("next", text)}
          data-guide="hotkey"
          data-help="#hotkey"
        />
        {#if app.hotkey_note}<p class="under warn" role="status">{app.hotkey_note}</p>{/if}
      </div>
      <div class="set-row">
        <span class="ink2" aria-hidden="true">EQ off and on, to compare</span>
        <KeyBox
          value={app.onoff_hotkey}
          name="EQ off and on, to compare"
          tooltip={helpOf("#onoff-hotkey").line}
          onkey={(text) => setKey("onoff", text)}
          data-guide="onoff-hotkey"
          data-help="#onoff-hotkey"
        />
        {#if app.onoff_note}<p class="under warn" role="status">{app.onoff_note}</p>{/if}
      </div>
      <div class="set-row">
        <div class="under">
          <Check
            text="Match loudness when EQ is off"
            bind:checked={() => on("onoff_matched"), (v) => put("onoff_matched", v)}
            data-guide="onoff-matched"
            data-help="#onoff-matched"
          />
          <Check
            text="Match loudness of a device's profiles"
            bind:checked={() => on("profiles_matched"), (v) => put("profiles_matched", v)}
            data-guide="profiles-matched"
            data-help="#profiles-matched"
          />
        </div>
      </div>
    </section>

    <section aria-labelledby="set-apo">
      <h2 id="set-apo" class="card-title">Equalizer APO</h2>
      <p class={["state", apo.linked ? "good" : "warn"]}>
        {#if !apo.linked}<Icon name="warning" />{/if}<span>{apo.state}</span>
      </p>
      {#if apo.folder_line}<p class="ink2">{apo.folder_line}</p>{/if}
      <div class="row buttons apart">
        <div class="row">
          {#if apo.found && !apo.linked}
            <Button kind="accent" icon="tools" bind:el={addEl} data-guide="apo-add" onclick={setUp}
              >Add AutoEQ Studio to APO</Button
            >
          {/if}
          {#if apo.configurator}
            <Button
              icon="open_new"
              data-guide="apo-configurator"
              onclick={() => opens(call("apo_open", { what: "configurator" }), "APO's Configurator")}
              >Open APO's Configurator</Button
            >
          {/if}
          {#if apo.found}
            <Button
              icon="folder"
              data-guide="apo-folder"
              onclick={() => opens(call("apo_open", { what: "config" }), "Open the folder")}>Open APO's config folder</Button
            >
          {/if}
        </div>
        {#if apo.linked}
          <Button icon="remove" bind:el={removeEl} data-guide="apo-remove" onclick={() => once(remove)}
            >Remove AutoEQ Studio from APO</Button
          >
        {/if}
      </div>
    </section>

    <section aria-labelledby="set-files">
      <h2 id="set-files" class="card-title">Your files</h2>
      <p class="ink2">Targets, measurements, and saved EQs are stored in:</p>
      <p class="path">{`${app.files_folder}   ${app.files_custom ? "(custom)" : "(default)"}`}</p>
      <div class="row buttons">
        <Button
          icon="folder"
          tooltip={helpOf("#files-folder").line}
          data-guide="files-open"
          data-help="#files-folder"
          onclick={() => opens(call("files_open_folder"), "Your files")}>Open the folder</Button
        >
        <Button
          icon="change_folder"
          tooltip={helpOf("#files-folder").line}
          data-guide="files-change"
          data-help="#files-folder"
          onclick={() => once(() => changeFolder(shell))}>Change</Button
        >
      </div>
      <p class="ink2 backup">Back up your devices, profiles, settings, History, and files to a single .zip</p>
      <div class="row buttons">
        <Button
          icon="backup"
          tooltip={helpOf("#backup").line}
          data-guide="backup-save"
          data-help="#backup"
          onclick={() => once(() => saveBackup(shell))}>Save a backup</Button
        >
        <Button
          icon="restore"
          tooltip={helpOf("#backup").line}
          data-guide="backup-load"
          data-help="#backup"
          onclick={() => once(() => loadBackup(shell))}>Load a backup</Button
        >
      </div>
    </section>
  </div>
</div>

{#if selecting}<FeaturesBox {shell} onclose={() => (selecting = false)} />{/if}

<style>
  .column {
    max-width: 720px;
    padding-bottom: 28px;
  }
  section {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    margin-top: 36px;
  }
  section:first-child {
    margin-top: 4px;
  }
  .card-title {
    margin-bottom: 8px;
  }
  section > :global(.check),
  .under > :global(.check) {
    display: flex;
    min-height: 32px;
  }
  p {
    max-width: 100%;
    overflow-wrap: anywhere;
  }
  .set-row {
    display: grid;
    grid-template-columns: 220px minmax(0, 1fr);
    align-items: center;
    width: 100%;
    min-height: 32px;
    margin-top: 4px;
  }
  .set-row + p {
    margin-top: 8px;
  }
  .under {
    grid-column: 2;
  }
  p.under {
    margin: 2px 0 4px;
  }
  .state {
    display: flex;
    gap: 8px;
  }
  .state > :global(svg.i) {
    margin-top: 2px;
  }
  .path {
    white-space: pre-wrap;
  }
  .buttons {
    margin-top: 8px;
  }
  .apart {
    column-gap: 12px;
  }
  .backup {
    margin-top: 20px;
  }
</style>
