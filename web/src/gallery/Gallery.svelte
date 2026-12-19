<!-- Every base component on one page, in today's words, and every symbol by its name, for pictures in light and dark
     (tests\pictures.mjs) and for a look while working on the theme. Development builds only (router.ts):
     ?window=gallery. On opening it shows a "do this first" bubble, an ⓘ's bubble, a message with Undo and a menu, as
     they look over a window. -->
<script lang="ts">
  import { onMount, tick } from "svelte";
  import Button from "../lib/ui/Button.svelte";
  import Card from "../lib/ui/Card.svelte";
  import Check from "../lib/ui/Check.svelte";
  import Dialog from "../lib/ui/Dialog.svelte";
  import Field from "../lib/ui/Field.svelte";
  import Fold from "../lib/ui/Fold.svelte";
  import Footer from "../lib/ui/Footer.svelte";
  import Icon from "../lib/ui/Icon.svelte";
  import InfoMark from "../lib/ui/InfoMark.svelte";
  import NumberBox from "../lib/ui/NumberBox.svelte";
  import Radio from "../lib/ui/Radio.svelte";
  import ScrollArea from "../lib/ui/ScrollArea.svelte";
  import Segmented from "../lib/ui/Segmented.svelte";
  import Select from "../lib/ui/Select.svelte";
  import Table from "../lib/ui/Table.svelte";
  import Tabs from "../lib/ui/Tabs.svelte";
  import WarningBar from "../lib/ui/WarningBar.svelte";
  import { say, showInfo, tell } from "../lib/ui/bubbles.svelte";
  import { ICON_NAMES } from "../lib/ui/icons";
  import type { MenuItem } from "../lib/ui/menu";
  import type { SelectItem } from "../lib/ui/select";
  import type { Words } from "../lib/ui/words";

  const APPS: SelectItem[] = [
    "Equalizer APO",
    "Peace",
    "Wavelet",
    "Poweramp",
    "Qudelix 5K",
    "FiiO Control",
    "Moondrop Link",
    "HiBy Music (and HiBy devices)",
    "UAPP",
    "Neutron",
    "EasyEffects",
    "JamesDSP",
    "PulseEffects",
    "SoundSource",
    "eqMac",
    "Roon",
    "foobar2000",
    "Viper4Windows",
  ].map((text) => ({ value: text, text }));
  const BEST: SelectItem[] = [
    { value: "fewest", text: "Fewest filters for the same sound" },
    { value: "lowest", text: "Lowest error" },
  ];
  const LONG_NAME = "Truthear GATe (Wide Bore Tips) (L800 IEM)  (10 files)";
  const NAMES: SelectItem[] = [LONG_NAME, "Truthear Gate (oratory1990)", "KZ ZS10 Pro"].map((text) => ({
    value: text,
    text,
  }));
  const USE_ON: MenuItem[] = [
    { text: "Headphones (FiiO KA17)", end: "active", onclick: () => {} },
    { text: "Speakers (Realtek(R) Audio)", end: "connected", onclick: () => {} },
    { text: "Other devices", items: [{ text: "Headphones (Galaxy Buds2 Pro)", onclick: () => {} }] },
    { kind: "separator" },
    { text: "Update a profile", items: [{ text: "Truthear GATe (Diffuse field)", onclick: () => {} }] },
  ];
  const TRAY: MenuItem[] = [
    { text: "Open AutoEQ Studio", strong: true, onclick: () => {} },
    { kind: "separator" },
    { kind: "note", text: "Headphones (FiiO KA17)" },
    { text: "Off", onclick: () => {} },
    { text: "Truthear GATe (Diffuse field)", checked: true, onclick: () => {} },
    { text: "Truthear GATe (HMS II.3)", onclick: () => {} },
    { kind: "separator" },
    { text: "EQ off, to compare", end: "Ctrl+Alt+Space", onclick: () => {} },
    { kind: "separator" },
    { text: "Delete", danger: true, onclick: () => {} },
  ];
  const PROFILES = [
    { name: "Galaxy Buds2 Pro (Harman)", eq: "10 filters, pre-amp -6.6 dB", used: "Headphones (Galaxy Buds2 Pro)" },
    { name: "Truthear GATe (Diffuse field)", eq: "9 filters, pre-amp -4.1 dB", used: "Headphones (FiiO KA17)" },
    { name: "KZ ZS10 Pro (Harman 2019)", eq: "GraphicEQ, pre-amp -3 dB", used: "" },
  ];
  const COLUMNS = [
    { key: "name", title: "Name" },
    { key: "eq", title: "EQ" },
    { key: "used", title: "Used by" },
  ];
  const INFO: Words = [
    "Band shapes for this app aren't published, so the actual EQ may differ slightly from the preview. ",
    { link: "source", text: "Source" },
  ];

  let app = $state<string | null>(null);
  let best = $state<string | null>("fewest");
  let name = $state<string | null>(LONG_NAME);
  let longApp = $state<string | null>("Peace");
  let screen = $state("eq");
  let way = $state("auto");
  let tab = $state("all");
  let pane = $state("choose");
  let shelf = $state(true);
  let picked = $state("diffuse");
  let chosenRow = $state(1);
  let fileName = $state("Truthear GATe 10 filters");
  let search = $state("gate");
  let wrong = $state("abc");
  let ear = $state("0.25");
  let bass = $state("3.0");
  let foldOpen = $state(true);
  let calculate = $state<HTMLButtonElement>();
  let saveFilters = $state<HTMLButtonElement>();
  let tray = $state<HTMLButtonElement>();
  let mark = $state<HTMLButtonElement>();
  let footer = $state<Footer>();

  onMount(() => {
    document.documentElement.classList.add("gallery");
    void (async () => {
      await tick();
      await document.fonts?.ready;
      footer?.say("Removed “#2 · Best fit” from the list", 0, () => {});
      tray?.click();
      await tick();
      if (calculate) tell(calculate, "Select a target and a measurement first.");
      if (mark) showInfo(mark, INFO, () => {});
      say("Removed “KZ ZS10 Pro” from EQs to compare", { ms: 0, undo: () => {}, anchor: saveFilters });
      document.documentElement.dataset.ready = "";
    })();
    return () => document.documentElement.classList.remove("gallery");
  });
</script>

<main class="gallery-page">
  <header class="top">
    <span class="brand">AutoEQ Studio</span>
    <Tabs
      name="Screens"
      bind:value={screen}
      items={[
        { value: "eq", text: "Make an EQ" },
        { value: "devices", text: "Devices" },
        { value: "profiles", text: "Profiles" },
        { value: "settings", text: "Settings" },
      ]}
    />
  </header>

  <div class="grid">
    <Card title="Text">
      <div class="stack">
        <h2 class="sect-title">EQ method</h2>
        <p>Select a target and a measurement first.</p>
        <p class="ink2">Fit range 20 Hz–10 kHz</p>
        <p class="muted">No filters. Click Add filter.</p>
        <p class="small ink2">36 EQs, 1 to 32 filters · ~3.3 min</p>
        <p class="caption muted">samples\measurements · 10 files</p>
        <p class="strong">Settings to try</p>
        <p class="good">✓ recommended</p>
        <p class="err">Enter a number</p>
        <p class="warn">Can't write to APO's config folder</p>
        <p><a href="#downloads">Open the downloads folder</a></p>
        <p class="row">
          <span class="chip">5128</span><span class="chip quiet">Offline</span><span class="chip acc">In use</span>
          <span class="default-tag">default</span>
        </p>
        <p class="row"><span class="tag">Pre-amp -6.6 dB</span><span class="tag">Maximum gain +5.4 dB</span></p>
      </div>
    </Card>

    <Card title="Buttons">
      <div class="stack">
        <div class="row">
          <Button>Sources</Button>
          <Button kind="accent" bind:el={calculate}>Calculate</Button>
          <Button kind="quiet">Revert to defaults</Button>
          <Button pressed={true}>2 Selected EQ (#1)</Button>
        </div>
        <div class="row">
          <Button kind="danger">Delete</Button>
          <Button disabled>Save filters</Button>
          <Button kind="accent" disabled>Calculate</Button>
          <Button icon="add" menu={[{ text: "Import EQ files", onclick: () => {} }, { text: "Make an EQ", onclick: () => {} }]}
            >Add a profile</Button
          >
        </div>
        <div class="row">
          <Button icon="find" tooltip="Find" />
          <Button
            icon="add"
            tooltip="Add"
            menu={[
              { text: "From this PC", onclick: () => {} },
              { text: "Trace a graph image", onclick: () => {} },
            ]}
          />
          <Button icon="history" tooltip="History" />
          <Button icon="undo" kind="quiet">Undo</Button>
          <Button kind="accent" menu={USE_ON}>Use on device</Button>
        </div>
      </div>
    </Card>

    <Card title="Boxes">
      <div class="stack">
        <Field bind:value={fileName} name="File name" width={300} />
        <Field placeholder="Name of your target" width={300} />
        <Field search bind:value={search} placeholder="Search…" width={300} />
        <Field bind:value={wrong} bad="Enter a number" name="Same sound below (dB)" width={110} />
        <div class="row">
          <NumberBox bind:value={ear} name="Same sound below (dB)" />
          <NumberBox bind:value={bass} name="Bass" arrows width={90} />
        </div>
      </div>
    </Card>

    <Card title="Drop-down lists">
      <div class="stack">
        <Select items={APPS} sort bind:value={app} placeholder="Select your EQ app" name="Your EQ app" width={300} />
        <Select items={BEST} bind:value={best} name="Best result" />
        <Select items={NAMES} bind:value={name} name="Measurement" width={200} />
        <Select items={APPS} sort bind:value={longApp} name="EQ apps" width={300} />
      </div>
    </Card>

    <Card title="Ticks and round buttons">
      <div class="column">
        <Check bind:checked={shelf} text="Convert the target to the 5128 rig" />
        <Check checked={false} text="Low shelf" />
        <Check checked={true} disabled text="Same level" />
        <Radio name="eq" value="off" bind:group={picked} text="Off" />
        <Radio name="eq" value="diffuse" bind:group={picked} text="Truthear GATe (Diffuse field)" sub="10 filters, pre-amp -6.6 dB" />
      </div>
    </Card>

    <Card title="Tabs and segments">
      <div class="stack">
        <Segmented
          name="EQ method"
          bind:value={way}
          items={[
            { value: "auto", text: "Automatic" },
            { value: "manual", text: "Manual" },
          ]}
        />
        <Segmented
          name="Where"
          bind:value={tab}
          items={[
            { value: "all", text: "All", count: 13 },
            { value: "app", text: "In the app", count: 1 },
            { value: "pc", text: "This PC", count: 2 },
            { value: "online", text: "Online databases", count: 10 },
          ]}
        />
        <div class="panel-tabs">
          <Segmented
            name="Panel"
            wide
            bind:value={pane}
            items={[
              { value: "choose", text: "Choose" },
              { value: "result", text: "Your result" },
            ]}
          />
        </div>
      </div>
    </Card>

    <Card title="Folds">
      <Fold title="Settings" summary="Fit range 20 Hz–10 kHz" />
      <Fold title="Filters" summary="10 · Pre-amp -6.6 dB" bind:open={foldOpen}>
        {#snippet head()}<Button kind="quiet">Revert to defaults</Button>{/snippet}
        <p class="ink2 fold-body">Fit range (Hz): 20 to 10000</p>
      </Fold>
    </Card>

    <Card title="Warnings">
      <div class="stack">
        <WarningBar
          text="Equalizer APO isn't installed on this device, so EQ won't apply."
          action="Open APO Configurator"
        />
        <span class="progress"><span style="width: 62%"></span></span>
        <div class="row"><span class="switch on"></span><span class="switch"></span></div>
      </div>
    </Card>

    <div class="wide">
      <Card title="Table">
        <div class="tables">
          <Table name="Profiles" columns={COLUMNS} rows={PROFILES} bind:chosen={chosenRow} />
          <Table name="History" columns={COLUMNS} rows={[]} empty="No EQs yet. Saved or copied EQs appear here." />
        </div>
      </Card>
    </div>

    <Card title="A window's last row">
      <div class="win foot-demo">
        <Footer bind:this={footer}>
          {#snippet extras()}<Button>Clear history</Button>{/snippet}
          {#snippet main()}<Button kind="accent">Show</Button>{/snippet}
        </Footer>
      </div>
    </Card>

    <Card title="A dialog">
      <Dialog inline open title="Rename the device" verb="Rename" onverb={() => {}}>
        <span>Your name for this device</span>
        <Field placeholder="Headphones (FiiO KA17)" name="Your name for this device" />
        <p class="ink2 small">Leave blank to use the Windows name</p>
      </Dialog>
    </Card>

    <Card title="A question">
      <Dialog inline open danger title="Delete the profile" verb="Delete" onverb={() => {}}>
        <p class="strong">Delete “Galaxy Buds2 Pro (Harman)” and its file?</p>
        <p class="ink2">This also removes it from Headphones (Galaxy Buds2 Pro).</p>
      </Dialog>
    </Card>

    <Card title="A part that scrolls">
      <div class="scroll-demo">
        <ScrollArea>
          {#each PROFILES.concat(PROFILES) as p, i (i)}
            <div class="list-row" class:selected={i === 0}>
              <span class="dot"></span><span class="name">{p.used || "Speakers (Realtek(R) Audio)"}</span>
              <span class="sub">{p.eq}</span>
            </div>
          {/each}
        </ScrollArea>
      </div>
    </Card>

    <Card title="A menu">
      <div class="menu-demo">
        <Button bind:el={tray} menu={TRAY}>The tray's menu</Button>
      </div>
    </Card>

    <div class="wide">
      <Card title="Bubbles">
        <div class="bubble-demo">
          <div><Button kind="accent" bind:el={calculate}>Calculate</Button></div>
          <div class="row">Your EQ app <InfoMark words={INFO} name="Your EQ app" bind:el={mark} links={() => {}} /></div>
          <div><Button bind:el={saveFilters}>Save filters</Button></div>
        </div>
      </Card>
    </div>

    <div class="wide">
      <Card title="Symbols">
        <div class="symbols">
          {#each ICON_NAMES as name (name)}
            <span class="symbol"><Icon {name} /><span class="caption ink2">{name}</span></span>
          {/each}
        </div>
      </Card>
    </div>
  </div>
</main>

<style>
  :global(html.gallery),
  :global(html.gallery body) {
    height: auto;
    overflow: auto;
  }
  .gallery-page {
    padding: 0 var(--page-pad) var(--page-pad);
    max-width: 1040px;
  }
  .top {
    display: flex;
    align-items: center;
    gap: 24px;
    height: 48px;
    margin: 0 calc(-1 * var(--page-pad)) 20px;
    padding-left: 14px;
    border-bottom: 1px solid var(--line);
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 28px 40px;
    align-items: start;
  }
  .wide {
    grid-column: 1 / -1;
  }
  .tables {
    display: grid;
    grid-template-columns: 3fr 2fr;
    gap: 24px;
  }
  .panel-tabs {
    width: 290px;
  }
  .fold-body {
    padding: 4px 0 8px 20px;
  }
  .foot-demo {
    box-shadow: none;
  }
  .scroll-demo {
    display: flex;
    height: 150px;
    border: 1px solid var(--line);
    border-radius: 8px;
    padding: 6px 0 6px 6px;
  }
  .scroll-demo :global(.scroll-area) {
    flex: 1;
  }
  .list-row .dot {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    grid-row: 1 / span 2;
    background: var(--good);
  }
  .column {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 6px;
  }
  .menu-demo {
    height: 400px;
  }
  .symbols {
    display: grid;
    grid-template-columns: repeat(6, minmax(0, 1fr));
    gap: 10px 12px;
  }
  .symbol {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
  }
  .bubble-demo {
    display: grid;
    grid-template-rows: repeat(3, 150px);
    align-items: start;
    padding-left: 120px;
  }
</style>
