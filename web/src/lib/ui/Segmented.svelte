<!-- Segments in one pill (demo G: Automatic / Manual, Choose / Your result, Find's tabs with their counts). The arrows
     move between them and choose. -->
<script lang="ts" generics="V">
  import { tip } from "./tooltip";
  import { tabFromKey, type TabItem } from "./tablist";
  import type { DataAttributes } from "./attrs";

  interface Props extends DataAttributes {
    items: TabItem<V>[];
    value?: V;
    name?: string;
    small?: boolean;
    /** stretched to the width it is given, each segment as wide (the panel's tabs) */
    wide?: boolean;
    onchoose?: (value: V) => void;
  }
  let { items, value = $bindable(), name, small = false, wide = false, onchoose, ...data }: Props = $props();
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

<div class={["tabs", small && "small", wide && "wide"]} role="tablist" aria-label={name} {...data}>
  {#each items as item, i (i)}
    <button
      bind:this={els[i]}
      type="button"
      class={["tab", item.value === value && "selected"]}
      role="tab"
      aria-selected={item.value === value}
      tabindex={i === at ? 0 : -1}
      disabled={item.disabled}
      use:tip={item.tip}
      onclick={() => choose(i)}
      onkeydown={(e) => key(e, i)}
    >
      {item.text}{#if item.count !== undefined}<i>{item.count}</i>{/if}
    </button>
  {/each}
</div>

<style>
  .wide {
    display: flex;
  }
  .wide > .tab {
    flex: 1;
    justify-content: center;
  }
</style>
