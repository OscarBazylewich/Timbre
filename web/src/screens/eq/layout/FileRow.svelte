<!-- Target or Measurement: its list, Find, Add with its menu, and what is given after them (the Target's Adjust). -->
<script lang="ts">
  import type { Snippet } from "svelte";
  import { Button, type SelectItem } from "../../../lib/ui";
  import LongSelect from "../../../lib/ui/LongSelect.svelte";
  import { addFiles } from "./add";
  import type { MakeEq } from "./eq.svelte";

  interface Props {
    eq: MakeEq;
    kind: "target" | "measurement";
    items: readonly SelectItem[];
    value: string | null;
    onchoose: (value: string) => void;
    children?: Snippet;
  }
  let { eq, kind, items, value, onchoose, children }: Props = $props();

  const none = $derived(!items.length);
  const name = $derived(kind === "target" ? "Target" : "Measurement");
  const fromPc = () => void addFiles(eq, kind);
</script>

<div class={["row", none && "none"]} role="group" aria-label={name}>
  <LongSelect
    {name}
    {value}
    {onchoose}
    choices={items.map((it) => ({ key: it.value, words: it.text }))}
    placeholder={none ? `No ${kind}s: click Find or Add` : `Select a ${kind}`}
    data-guide={`${kind}-list`}
    data-help={`slot:${kind}`}
  />
  <Button
    icon="find"
    name="Find"
    tooltip="Find in local files and online databases"
    data-guide={`${kind}-find`}
    onclick={() => void eq.find(kind)}
  />
  {#if eq.shows("trace")}
    <Button
      icon="add"
      tooltip="Add"
      menu={[
        { text: "From this PC", onclick: fromPc },
        { text: "Trace a graph image", onclick: () => void eq.open("tracer") },
      ]}
      data-guide={`${kind}-add`}
    />
  {:else}
    <Button icon="add" name="Add" tooltip="Add from this PC" data-guide={`${kind}-add`} onclick={fromPc} />
  {/if}
  {@render children?.()}
</div>

<style>
  .row {
    display: flex;
    align-items: center;
    gap: 2px;
  }
  .row > :global(.combo) {
    flex: 1;
    min-width: 0;
    margin-right: 4px;
  }
  /* (with no files the panel has no room for the words in one line: they go on in a second, never cut) */
  .row.none > :global(.combo.placeholder) {
    height: 40px;
    line-height: 16px;
  }
  /* ("Select a measurement" fits on one line but at the window's smallest) */
  .row:not(.none) > :global(.combo.placeholder) {
    height: auto;
    min-height: 32px;
    padding-block: 3px;
    line-height: 16px;
  }
  .row > :global(.combo.placeholder .shown) {
    white-space: normal;
  }
  .row > :global(.btn) {
    flex: none;
  }
</style>
