<!-- A button in the demos' look. kind: plain (a faint fill), accent (the main action: one per card or window), quiet
     (no fill until pointed at), danger (Delete's words in red). icon: a symbol beside the words, or alone (the demos'
     "Mixed" style for small tools: then its tooltip is its name). pressed: an on/off button (a tool, a version).
     menu: a button with a menu (a chevron at its right). -->
<script lang="ts">
  import type { Snippet } from "svelte";
  import type { HTMLButtonAttributes } from "svelte/elements";
  import Icon from "./Icon.svelte";
  import Menu from "./Menu.svelte";
  import type { IconName } from "./icons";
  import type { MenuItem } from "./menu";
  import { tip } from "./tooltip";
  import { readerName } from "./words";

  interface Props extends Omit<HTMLButtonAttributes, "children" | "class" | "type"> {
    kind?: "plain" | "accent" | "quiet" | "danger";
    icon?: IconName;
    tooltip?: string;
    /** its screen-reader name, when its words or tooltip don't say it */
    name?: string;
    pressed?: boolean;
    menu?: MenuItem[];
    el?: HTMLButtonElement;
    class?: string;
    children?: Snippet;
  }
  let {
    kind = "plain",
    icon,
    tooltip,
    name,
    pressed,
    menu,
    el = $bindable(),
    class: cls = "",
    children,
    onclick,
    ...rest
  }: Props = $props();

  let menuOpen = $state(false);
  const alone = $derived(!children);

  function click(e: MouseEvent & { currentTarget: EventTarget & HTMLButtonElement }) {
    if (menu) {
      menuOpen = !menuOpen;
      return;
    }
    onclick?.(e);
  }
</script>

<button
  bind:this={el}
  type="button"
  class={[
    "btn",
    kind !== "plain" && kind,
    alone && "icon-only",
    pressed && "pressed",
    menu && "has-menu",
    menuOpen && "open",
    cls,
  ]}
  aria-label={name ?? (alone && tooltip ? readerName(tooltip) : undefined)}
  aria-pressed={pressed}
  aria-haspopup={menu ? "menu" : undefined}
  aria-expanded={menu ? menuOpen : undefined}
  use:tip={tooltip}
  onclick={click}
  {...rest}
>
  {#if icon}<Icon name={icon} />{/if}
  {#if children}{@render children()}{/if}
  {#if menu}<Icon name="chevron_down" class="chev" />{/if}
</button>
{#if menu && menuOpen && el}
  <Menu items={menu} anchor={el} name={name ?? undefined} onclose={() => (menuOpen = false)} />
{/if}
