<!-- A drop-down list whose choices can be longer than its box: a choice that ends in "…" there is whole in the box's
     tooltip (and in the open list). -->
<script lang="ts">
  import Select from "../../../lib/ui/Select.svelte";
  import type { DataAttributes } from "../../../lib/ui/attrs";

  interface Props extends DataAttributes {
    choices: { key: string; words: string }[];
    value: string | null;
    name: string;
    placeholder?: string;
    disabled?: boolean;
    tooltip?: string;
    onchoose: (key: string) => void;
  }
  let { choices, value, tooltip = "", ...rest }: Props = $props();

  let el = $state<HTMLElement>();
  let cut = $state("");
  const words = $derived(choices.find((c) => c.key === value)?.words ?? "");

  $effect(() => {
    const [box, chosen] = [el, words];
    if (!box || typeof ResizeObserver === "undefined") return;
    // (the words shown are as wide as the box leaves them)
    const measure = () => {
      const part = box.querySelector(".shown");
      cut = part && part.scrollWidth > part.clientWidth ? chosen : "";
    };
    measure();
    const watch = new ResizeObserver(measure);
    watch.observe(box);
    return () => watch.disconnect();
  });
</script>

<Select
  bind:el
  items={choices.map((c) => ({ text: c.words, value: c.key }))}
  {value}
  tooltip={[tooltip, cut].filter(Boolean).join("\n")}
  {...rest}
/>
