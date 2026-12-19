<!-- A fold (demo I's details.fold): its title is the button, a chevron at its left (right closed, down open), a short
     gray summary after it while closed, and controls in its head while open (`head`: Revert to defaults). -->
<script lang="ts">
  import type { Snippet } from "svelte";
  import Icon from "./Icon.svelte";
  import type { DataAttributes } from "./attrs";

  interface Props extends DataAttributes {
    title: string;
    summary?: string;
    open?: boolean;
    head?: Snippet;
    children?: Snippet;
    ontoggle?: (open: boolean) => void;
  }
  let { title, summary = "", open = $bindable(false), head, children, ontoggle, ...data }: Props = $props();
</script>

<details class="fold" bind:open ontoggle={(e) => ontoggle?.(e.currentTarget.open)} {...data}>
  <summary>
    <Icon name="chevron_right" class="chev" />
    <span class="strong">{title}</span>
    {#if summary}<span class="ink2 when-closed">{summary}</span>{/if}
    {#if head}<span class="when-open head">{@render head()}</span>{/if}
  </summary>
  {#if children}{@render children()}{/if}
</details>

<style>
  .head {
    align-items: center;
    gap: 6px;
  }
</style>
