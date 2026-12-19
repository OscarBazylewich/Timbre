<!-- A round button of a group (one of them on: bind:group), with its words and an optional gray line under them. -->
<script lang="ts" generics="V">
  import type { Snippet } from "svelte";
  import { tip } from "./tooltip";
  import type { DataAttributes } from "./attrs";

  interface Props extends DataAttributes {
    group?: V;
    value: V;
    name: string;
    text?: string;
    sub?: string;
    tooltip?: string;
    disabled?: boolean;
    onchange?: (value: V) => void;
    children?: Snippet;
  }
  let { group = $bindable(), value, name, text = "", sub = "", tooltip, disabled = false, onchange, children, ...data }: Props =
    $props();
</script>

<label class="radio" use:tip={tooltip}>
  <input
    type="radio"
    {name}
    {disabled}
    checked={group === value}
    {...data}
    onchange={() => {
      group = value;
      onchange?.(value);
    }}
  />
  <span class="words">
    {#if children}{@render children()}{:else}{text}{/if}
    {#if sub}<span class="sub">{sub}</span>{/if}
  </span>
</label>

<style>
  .words {
    min-width: 0;
  }
</style>
