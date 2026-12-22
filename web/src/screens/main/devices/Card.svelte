<!-- The chosen device's card (SH-DV-07 to 24): its name with Rename and Remove, the warning that Equalizer APO isn't on
     it, its EQs, whether Equalizer APO uses the one that is on, and how to switch them. Made once: a redraw changes
     what changed, so a control keeps its focus (devices.svelte.ts gives it on when its row goes). -->
<script lang="ts">
  import type { DeviceCard } from "../../../lib/api/types/DeviceCard.gen";
  import { Button, Icon, Radio, tip, type MenuItem } from "../../../lib/ui";
  import { IMPORT } from "../profiles/import";
  import type { Shell } from "../shell.svelte";
  import Cut from "./Cut.svelte";
  import type { Devices } from "./devices.svelte";

  let { shell, devices, card }: { shell: Shell; devices: Devices; card: DeviceCard } = $props();
  const line = $derived(devices.line);
  const bad = $derived(line?.look === "warn");

  const add = $derived<MenuItem[]>([
    ...card.add.map((p) => ({ text: p.name, onclick: () => void devices.add(p.id) })),
    ...(card.add.length ? [{ kind: "separator" as const }] : []),
    { text: IMPORT, onclick: () => void devices.importHere() },
    { text: "Make an EQ", onclick: () => shell.show("eq") },
  ]);
</script>

<div class="card">
  <div class="head">
    <div class="who">
      <h2>{card.name}</h2>
      <p class="ink2">{card.state}</p>
    </div>
    <div class="acts">
      <Button name={`Rename ${card.name}`} data-guide="dev-rename" data-help="#dev-rename" onclick={() => void devices.rename()}
        >Rename</Button
      >
      <Button
        bind:el={devices.removeEl}
        tooltip="Its profiles stay in Profiles"
        name={`Remove ${card.name} from Devices`}
        data-guide="dev-remove"
        data-help="#dev-remove"
        onclick={() => void devices.remove()}>Remove</Button
      >
    </div>
  </div>

  {#if card.no_apo}
    <div class="infobar no-apo">
      <Icon name="warning" said="Warning" />
      <p>{card.no_apo}</p>
      {#if card.configurator}
        <Button data-guide="dev-configurator" onclick={() => devices.openConfigurator()}>Open APO's Configurator</Button>
      {/if}
    </div>
  {/if}

  <div class="eqs" role="radiogroup" aria-labelledby="dev-eqs">
    <h3 id="dev-eqs">EQ for this device</h3>
    <div class="item">
      <Radio
        name="dev-eq"
        value={null}
        group={devices.active}
        text="Off"
        sub={card.off_note ?? ""}
        onchange={() => void devices.setEq(null)}
        data-guide="dev-off"
      />
    </div>
    {#each card.profiles as p (p.id)}
      <div class="item">
        <Radio
          name="dev-eq"
          value={p.id}
          group={devices.active}
          sub={p.line}
          onchange={() => void devices.setEq(p.id)}
          data-guide={`dev-profile:${p.id}`}><Cut words={p.name} /></Radio
        >
        <Button
          icon="rename"
          tooltip="Rename"
          name={`Rename ${p.name}`}
          data-guide={`dev-eq-rename:${p.id}`}
          data-help="#dev-eq-rename"
          onclick={() => void devices.renameProfile(p.id, p.name)}
        />
        <Button
          icon="remove"
          class="off"
          tooltip="Remove from this device. It stays in Profiles."
          name={`Remove ${p.name} from this device`}
          data-guide={`dev-eq-remove:${p.id}`}
          onclick={() => void devices.takeOff(p.id)}
        />
      </div>
    {/each}
    <div class="add"><Button menu={add} data-guide="dev-add">Add a profile</Button></div>
  </div>

  {#if card.check}
    <!-- (one part for the line and the warning bar: Check again stays the same button, so it keeps the focus) -->
    <div class={["check", bad && "infobar"]} data-help="#dev-check">
      {#if bad}<Icon name="warning" said="Warning" />{/if}
      <p class={line?.look === "good" ? "good" : bad ? "" : "muted"} use:tip={line?.answer === line?.words ? "" : line?.answer}>
        {line?.words}
      </p>
      <Button
        bind:el={devices.checkEl}
        tooltip="Run Equalizer APO's read-only Benchmark again and show full results"
        data-guide="dev-check"
        onclick={() => void devices.check(true)}>Check again</Button
      >
    </div>
  {/if}

  <p class="small muted last">{card.last_line}</p>
</div>

<style>
  .card {
    max-width: 720px;
  }
  /* (in a narrow card the buttons go under the name) */
  .head {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-start;
    gap: var(--s3);
  }
  .who {
    flex: 1 1 220px;
    min-width: 0;
  }
  .acts {
    display: flex;
    gap: var(--s3);
  }
  h2 {
    font-size: 22px;
    line-height: 30px;
    letter-spacing: -0.2px;
    font-weight: 600;
    overflow-wrap: anywhere;
  }
  h3 {
    margin-bottom: var(--s2);
    font-weight: 600;
  }
  .no-apo {
    margin-top: var(--s4);
  }
  .eqs {
    margin-top: 36px;
  }
  .item {
    display: flex;
    align-items: center;
    gap: var(--s1);
    min-height: 36px;
  }
  .item > :global(.radio) {
    flex: 1;
    min-width: 0;
    align-items: flex-start;
    padding: 4px 0;
  }
  .item > :global(.off svg.i) {
    width: 12px;
    height: 12px;
  }
  .add {
    margin-top: var(--s2);
  }
  /* (many profiles: the menu scrolls inside, 4 px from the window's edges, as placeMenu puts it) */
  .add > :global(.menu) {
    max-height: calc(100vh - 8px);
    overflow-y: auto;
    overscroll-behavior: contain;
    scroll-padding: 5px;
  }
  .check {
    display: flex;
    align-items: center;
    gap: var(--s3);
    margin-top: 36px;
  }
  .check > p {
    flex: 1;
  }
  /* (the bars' words keep 180 px: in a narrow card their button goes under them) */
  .infobar {
    flex-wrap: wrap;
  }
  .infobar > p {
    flex: 1 1 180px;
  }
  p {
    min-width: 0;
    overflow-wrap: anywhere;
  }
  .last {
    margin-top: var(--s4);
  }
</style>
