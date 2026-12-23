<!-- EQ method in Choose (demo I; EQ-WAY, EQ-RUN, EQ-SET, EQ-MAN): Your EQ app, Automatic or Manual with its own rows,
     Settings, and the way's buttons, which Choose shows under it all (eq.foot). Made with the page and never gone: way.svelte.ts is its state, and
     runs.svelte.ts the EQs made, which Your result shows. -->
<script lang="ts">
  import { onMount, tick, untrack } from "svelte";
  import { Segmented, tip } from "../../../lib/ui";
  import { redraws } from "../../main/devices/redraws";
  import type { PartProps } from "../layout/slots";
  import { Adjusted } from "./adjusted";
  import Buttons from "./Buttons.svelte";
  import EqApp from "./EqApp.svelte";
  import Manual from "./Manual.svelte";
  import { Method, type Way } from "./way.svelte";
  import SettingsFold from "./SettingsFold.svelte";

  let { eq }: PartProps = $props();
  const method = untrack(() => new Method(eq));
  const adjusted = untrack(() => new Adjusted(eq, eq.settings));
  const { way } = $derived(method.seen);
  let root = $state<HTMLElement>();
  let manual = $state<Manual>();
  let buttons = $state<Buttons>();

  const WAYS: { value: Way; text: string }[] = [
    { value: "auto", text: "Automatic" },
    { value: "hand", text: "Manual" },
  ];

  onMount(() => {
    eq.foot = foot;
    if (method.way === "hand") void method.readProfiles();
    const profile = eq.onProfile((id) => void method.beginProfile(id));
    const drawn = redraws(() => {
      if (method.way === "hand") void method.readProfiles();
    });
    return () => {
      eq.foot = null;
      profile();
      drawn.stop();
      adjusted.end();
      method.end();
    };
  });

  const made = $derived(`${eq.device}\n${eq.target}`);
  let madeFor = untrack(() => made);
  $effect(() => {
    if (made === madeFor) return;
    madeFor = made;
    untrack(() => method.notDone());
  });
  $effect(() => {
    void eq.curves;
    void eq.note;
    untrack(() => void method.auto.curvesChanged());
  });
  $effect(() => {
    void eq.settings;
    untrack(() => {
      method.auto.settingsChanged();
      adjusted.settingsChanged();
    });
  });

  // (Your result comes to the front with a new EQ: the focus goes with it, to the panel's tab, not to the page's top)
  let pane = untrack(() => eq.pane);
  $effect.pre(() => {
    if (eq.pane === pane) return;
    pane = eq.pane;
    untrack(() => method.paneChanged());
    if (!root?.contains(document.activeElement) && !buttons?.focused()) return;
    const tabs = root?.closest(".panel")?.querySelector("[data-guide='pane']");
    void tick().then(() => tabs?.querySelector<HTMLElement>("[aria-selected='true']")?.focus());
  });
</script>

{#snippet foot()}
  <Buttons bind:this={buttons} {method} ontext={() => manual?.focusText()} />
{/snippet}

<div class="eq-method" bind:this={root}>
  <EqApp {eq} />
  {#if eq.shows("manual")}
    <div class="ways" data-help={way === "auto" ? "#make-way" : "#by-hand"}>
      <Segmented
        items={WAYS}
        value={way}
        name="EQ method"
        onchoose={(way) => method.setWay(way, { remember: true })}
        data-guide="make-way"
      />
    </div>
  {/if}
  {#if way === "auto"}
    <div class="field" role="group" aria-label="Settings to try" data-guide="settings-to-try" data-help="sa">
      <span class="label">Settings to try</span>
      <p class="tries" use:tip={method.auto.tooltip}>{method.auto.line}</p>
    </div>
  {:else}
    <Manual bind:this={manual} {method} start={() => buttons?.startButton()} />
  {/if}
  {#if eq.shows("settings")}<SettingsFold {method} />{/if}
</div>

<style>
  .eq-method :global(.label) {
    display: flex;
    align-items: center;
    min-height: 18px;
    margin-bottom: 6px;
    color: var(--muted);
    font-size: 11.5px;
    font-weight: 500;
  }
  .eq-method :global(.label > .info-mark) {
    margin: -3px 0; /* (the row is as high with it as without) */
  }
  .eq-method > :global(.field + .field) {
    margin-top: 14px;
  }
  .eq-method > :global(.field .combo) {
    width: 100%;
  }
  .ways {
    margin: 18px 0 16px;
  }
  .tries {
    min-height: 20px;
    font-weight: 600;
    line-height: 20px;
    overflow-wrap: anywhere;
  }
</style>
