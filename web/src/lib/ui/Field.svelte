<!-- A text box in the demos' look: a faint fill, the accent's line round it while typing, its gray placeholder; a
     wrong value's box with a red line (bad: the reason, shown as its tooltip). search: the search symbol before it and
     a clear button in it. Named for a screen reader by its placeholder unless given a name. -->
<script lang="ts">
  import type { HTMLInputAttributes } from "svelte/elements";
  import Icon from "./Icon.svelte";
  import { tip } from "./tooltip";
  import { readerName } from "./words";

  interface Props extends Omit<HTMLInputAttributes, "class" | "value" | "size"> {
    value?: string;
    placeholder?: string;
    name?: string;
    /** the reason a value is wrong ("Enter a number"), or "" */
    bad?: string;
    tooltip?: string;
    search?: boolean;
    width?: number;
    el?: HTMLInputElement;
    class?: string;
  }
  let {
    value = $bindable(""),
    placeholder = "",
    name,
    bad = "",
    tooltip,
    search = false,
    width,
    el = $bindable(),
    class: cls = "",
    ...rest
  }: Props = $props();

  const label = $derived(name ?? (placeholder ? readerName(placeholder) : undefined));

  // (the box emptied before its input event: bind:value reads the box's words then, and Svelte writes the box only
  // after this function, so the old words came back)
  function clear() {
    value = "";
    if (el) el.value = "";
    el?.focus();
    el?.dispatchEvent(new Event("input", { bubbles: true }));
  }
</script>

{#if search}
  <span class={["textbox", "search", bad && "bad", cls]} style:width={width ? `${width}px` : undefined}>
    <Icon name="find" />
    <input
      bind:this={el}
      bind:value
      type="text"
      {placeholder}
      aria-label={label}
      aria-invalid={bad ? "true" : undefined}
      spellcheck="false"
      use:tip={bad || tooltip}
      {...rest}
    />
    {#if value}
      <button type="button" class="clear" aria-label="Clear" tabindex="-1" onclick={clear}><Icon name="close" /></button>
    {/if}
  </span>
{:else}
  <input
    bind:this={el}
    bind:value
    type="text"
    class={["textbox", bad && "bad", cls]}
    style:width={width ? `${width}px` : undefined}
    {placeholder}
    aria-label={label}
    aria-invalid={bad ? "true" : undefined}
    spellcheck="false"
    use:tip={bad || tooltip}
    {...rest}
  />
{/if}
