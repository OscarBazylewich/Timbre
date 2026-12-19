<!-- The top bar's tabs: words, the chosen one underlined in the accent across its name (demo G). A symbol beside the
     words when given; `symbolsOnly` shows the symbols alone (a narrow window), each named by its words. -->
<script lang="ts" generics="V">
  import Icon from "./Icon.svelte";
  import type { IconName } from "./icons";
  import { tip } from "./tooltip";
  import { tabFromKey, type TabItem } from "./tablist";
  import type { DataAttributes } from "./attrs";

  interface Props extends DataAttributes {
    items: (TabItem<V> & { icon?: IconName })[];
    value?: V;
    name?: string;
    symbolsOnly?: boolean;
    onchoose?: (value: V) => void;
  }
  let { items, value = $bindable(), name, symbolsOnly = false, onchoose, ...data }: Props = $props();
  let els = $state<HTMLButtonElement[]>([]);
  const at = $derived(Math.max(0, items.findIndex((it) => it.value === value)));

  function choose(i: number) {
    const item = items[i];
    if (!item || item.disabled) return;
    if (item.value !== value) {
      value = item.value;
      onchoose?.(item.value);
    }
  }

  function key(e: KeyboardEvent, i: number) {
    const next = tabFromKey(e.key, items, i);
    if (next === i) return;
    e.preventDefault();
    choose(next);
    els[next]?.focus();
  }
</script>

<div class="nav" role="tablist" aria-label={name} {...data}>
  {#each items as item, i (i)}
    <button
      bind:this={els[i]}
      type="button"
      class={["nav-item", item.value === value && "selected"]}
      role="tab"
      aria-selected={item.value === value}
      aria-label={symbolsOnly && item.icon ? item.text : undefined}
      tabindex={i === at ? 0 : -1}
      disabled={item.disabled}
      use:tip={item.tip ?? (symbolsOnly && item.icon ? item.text : undefined)}
      onclick={() => choose(i)}
      onkeydown={(e) => key(e, i)}
    >
      {#if item.icon}<Icon name={item.icon} />{/if}{#if !(symbolsOnly && item.icon)}{item.text}{/if}
    </button>
  {/each}
</div>
