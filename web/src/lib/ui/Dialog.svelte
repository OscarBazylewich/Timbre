<!-- A dialog over its window in demo J's look: its title and ✕, its words, then its band (a line above): Cancel and
     the verb at the right, the verb in the accent and Enter's (from its box too). danger: a question whose verb can't
     be undone (Delete): the verb in red first, then Cancel in the accent, the safe default. Esc and ✕ cancel; a focused
     button takes Enter itself. -->
<script lang="ts">
  import type { Snippet } from "svelte";
  import Icon from "./Icon.svelte";
  import { enterPresses } from "./enter";
  import { popupOpened } from "./popups";
  import { tip } from "./tooltip";
  import type { DataAttributes } from "./attrs";

  interface Props extends DataAttributes {
    open?: boolean;
    title: string;
    verb: string;
    onverb: () => void;
    oncancel?: () => void;
    cancel?: string;
    danger?: boolean;
    /** the verb can't be pressed yet */
    verbOff?: boolean;
    width?: number;
    /** shown in its place on the page, not over the window (the gallery's picture, a demo of the Guide) */
    inline?: boolean;
    children?: Snippet;
  }
  let {
    open = $bindable(false),
    title,
    verb,
    onverb,
    oncancel,
    cancel = "Cancel",
    danger = false,
    verbOff = false,
    width = 420,
    inline = false,
    children,
    ...data
  }: Props = $props();

  let dlg = $state<HTMLDialogElement>();
  let verbBtn = $state<HTMLButtonElement>();
  let cancelBtn = $state<HTMLButtonElement>();
  const primary = () => (danger ? cancelBtn : verbBtn);

  $effect(() => {
    const d = dlg;
    if (!d || !open) return;
    if (!d.open) {
      if (typeof d.showModal === "function" && !inline) d.showModal();
      else d.setAttribute("open", "");
    }
    if (inline) return () => d.removeAttribute("open");
    const closed = popupOpened(d);
    // (the first box with its words chosen, else the default button)
    const box = d.querySelector<HTMLInputElement>(".win-body input[type='text'], .win-body textarea");
    if (box) {
      box.focus();
      box.select();
    } else primary()?.focus();
    return () => {
      closed();
      if (d.open) d.close();
      d.removeAttribute("open");
    };
  });

  function doCancel() {
    open = false;
    oncancel?.();
  }

  function doVerb() {
    if (verbOff) return;
    open = false;
    onverb();
  }
</script>

<dialog
  bind:this={dlg}
  class={["win", "dialog", inline && "inline"]}
  style:width={`${width}px`}
  aria-label={title}
  oncancel={(e) => {
    e.preventDefault();
    doCancel();
  }}
  use:enterPresses={{ button: primary, boxes: true }}
  {...data}
>
  {#if open}
    <div class="win-bar">
      <span class="win-title">{title}</span>
      <button type="button" class="win-x" aria-label="Close" use:tip={"Close"} onclick={doCancel}><Icon name="close" /></button>
    </div>
    <div class="win-body">
      {#if children}{@render children()}{/if}
    </div>
    <div class="win-foot">
      <span class="grow"></span>
      {#if danger}
        <button bind:this={verbBtn} type="button" class="btn danger" onclick={doVerb}>{verb}</button>
        <button bind:this={cancelBtn} type="button" class="btn accent" onclick={doCancel}>{cancel}</button>
      {:else}
        <button bind:this={cancelBtn} type="button" class="btn" onclick={doCancel}>{cancel}</button>
        <button bind:this={verbBtn} type="button" class="btn accent" disabled={verbOff} onclick={doVerb}>{verb}</button>
      {/if}
    </div>
  {/if}
</dialog>

<style>
  dialog {
    padding: 0;
    max-width: calc(100vw - 32px);
    max-height: calc(100vh - 32px);
  }
  dialog:not([open]) {
    display: none;
  }
  dialog::backdrop {
    background: rgb(0 0 0 / 0.3);
  }
  dialog.inline {
    position: static;
    margin: 0;
  }
</style>
