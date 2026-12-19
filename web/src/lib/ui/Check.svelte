<!-- A tick box with its words (they wrap: in one line they made a window wider), in the accent when on. -->
<script lang="ts">
  import type { Snippet } from "svelte";
  import type { HTMLInputAttributes } from "svelte/elements";
  import { tip } from "./tooltip";

  interface Props extends Omit<HTMLInputAttributes, "type" | "checked" | "children"> {
    checked?: boolean;
    text?: string;
    /** a gray line under the words */
    sub?: string;
    tooltip?: string;
    el?: HTMLInputElement;
    children?: Snippet;
  }
  let { checked = $bindable(false), text = "", sub = "", tooltip, el = $bindable(), children, ...rest }: Props = $props();
</script>

<label class="check" use:tip={tooltip}>
  <input bind:this={el} type="checkbox" bind:checked {...rest} />
  <span class="words">
    {#if children}{@render children()}{:else}{text}{/if}
    {#if sub}<span class="sub">{sub}</span>{/if}
  </span>
</label>

<style>
  .words {
    min-width: 0;
    overflow-wrap: anywhere;
  }
</style>
