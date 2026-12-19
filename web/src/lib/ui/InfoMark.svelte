<!-- The ⓘ after a label (Your EQ app, Start from, Manual's Filters, Adjust the target's table): its words in its
     tooltip; a click, Space or Enter shows them in a bubble where links work. Hidden with no words. Named "About
     <name>" (or "More information"), its words its description. -->
<script lang="ts">
  import Icon from "./Icon.svelte";
  import { showInfo } from "./bubbles.svelte";
  import { tip } from "./tooltip";
  import { plainText, type Words } from "./words";
  import type { DataAttributes } from "./attrs";

  interface Props extends DataAttributes {
    words: Words;
    /** what it is about, for its screen-reader name */
    name?: string;
    links?: (key: string) => void;
    el?: HTMLButtonElement;
  }
  let { words, name = "", links, el = $bindable(), ...data }: Props = $props();
  const text = $derived(plainText(words));
</script>

{#if text}
  <button
    bind:this={el}
    type="button"
    class="btn icon-only quiet info-mark"
    aria-label={name ? `About ${name}` : "More information"}
    use:tip={text}
    {...data}
    onclick={() => el && showInfo(el, words, links)}><Icon name="info" /></button
  >
{/if}

<style>
  .info-mark {
    width: 28px;
    min-width: 28px;
    height: 24px;
    min-height: 24px;
    cursor: pointer;
    vertical-align: middle;
  }
</style>
