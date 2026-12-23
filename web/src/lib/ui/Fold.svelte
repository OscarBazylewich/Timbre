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
    /** its title is clicked (or Enter or Space on it), before the fold opens or closes: `open` says which. A fold that
     * the app opens has only the toggle */
    onpress?: (open: boolean) => void;
  }
  let { title, summary = "", open = $bindable(false), head, children, ontoggle, onpress, ...data }: Props = $props();

  // (a press on the title leaves the focus where it was, as on 1.7.17's fold button, a tool button that a click
  // doesn't focus: Enter after it is still the box's that was being typed in, not the title's. A control in its head,
  // Revert to defaults, takes the focus as any button does)
  function keepFocus(e: MouseEvent & { currentTarget: HTMLElement }) {
    if (onTitle(e)) e.preventDefault();
  }
  function onTitle(e: MouseEvent & { currentTarget: HTMLElement }): boolean {
    const at = e.target instanceof Element ? e.target.closest("button, a[href], input, select, textarea, [tabindex], summary") : null;
    return at === e.currentTarget;
  }
</script>

<details class="fold" bind:open ontoggle={(e) => ontoggle?.(e.currentTarget.open)} {...data}>
  <summary onmousedown={keepFocus} onclick={(e) => onTitle(e) && onpress?.(!open)}>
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
