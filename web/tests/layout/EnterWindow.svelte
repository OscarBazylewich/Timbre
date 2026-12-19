<!-- A window for the Enter tests (lib\ui\enter.ts): its root takes Enter as a screen's root does, with every kind of
     control that has an Enter of its own in it, and a dialog. One Svelte tree, mounted outside the root as App.svelte
     mounts a screen: the components' own keys are Svelte's delegated handlers, which run where the tree is mounted,
     so this is where an Enter a control used could still reach the window's rule. `done` gets what each press did. -->
<script lang="ts">
  import Button from "../../src/lib/ui/Button.svelte";
  import Check from "../../src/lib/ui/Check.svelte";
  import Dialog from "../../src/lib/ui/Dialog.svelte";
  import Field from "../../src/lib/ui/Field.svelte";
  import Fold from "../../src/lib/ui/Fold.svelte";
  import Select from "../../src/lib/ui/Select.svelte";
  import Table from "../../src/lib/ui/Table.svelte";
  import { enterPresses } from "../../src/lib/ui/enter";

  let { done, dialog = false }: { done: string[]; dialog?: boolean } = $props();
  let main = $state<HTMLButtonElement>();

  const items = (texts: string[]) => texts.map((text) => ({ value: text, text }));
  const SHORT = items(["Lowest error", "Fewest filters", "Smoothest"]);
  // (past SEARCH_FROM choices: the list opens with its search box)
  const LONG = items(Array.from({ length: 20 }, (_, i) => `Rig ${i + 1}`));
</script>

<div class="win-body" use:enterPresses={() => main}>
  <Field name="File name" />
  <textarea aria-label="Notes"></textarea>
  <a
    href="#source"
    onclick={(e) => {
      e.preventDefault();
      done.push("link");
    }}>Source</a
  >
  <Fold title="Settings" summary="20 Hz to 20 kHz">
    {#snippet head()}<Button kind="quiet" onclick={() => done.push("Revert to defaults")}>Revert to defaults</Button>{/snippet}
    <p>Fit range</p>
  </Fold>
  <Select items={SHORT} value="Lowest error" name="Best result" onchoose={(v) => done.push(`chose ${v}`)} />
  <Select items={LONG} value="Rig 1" name="Rig" onchoose={(v) => done.push(`chose ${v}`)} />
  <Button menu={[{ text: "Import EQ files", onclick: () => done.push("Import EQ files") }]}>Files</Button>
  <Table
    columns={[{ key: "name", title: "Name" }]}
    rows={[{ name: "KZ ZS10 Pro" }, { name: "Truthear GATe" }]}
    chosen={0}
    name="EQs"
    onopen={(i) => done.push(`opened row ${i}`)}
  />
  <Check text="Low shelf" />
  <Button onclick={() => done.push("Sources")}>Sources</Button>
  <input type="button" value="Copy filters" onclick={() => done.push("Copy filters")} />
  <Button kind="accent" bind:el={main} onclick={() => done.push("Calculate")}>Calculate</Button>
</div>
{#if dialog}
  <Dialog open title="Save as a target" verb="Save" onverb={() => done.push("Save")} oncancel={() => done.push("Cancel")}>
    <input type="text" class="textbox" aria-label="Name of your target" value="My target" />
    <Select items={LONG} value="Rig 1" name="Rig of the target" onchoose={(v) => done.push(`chose ${v}`)} />
    <textarea aria-label="Note of the target"></textarea>
  </Dialog>
{/if}
