<!-- A question before Make an EQ opens (the move of an older copy's files), with up to three answers; the first is
     Enter's, the last is Esc's. It is put in the page itself: Make an EQ's own place is hidden until it is whole. -->
<script lang="ts">
  import { enterPresses, Icon, tip } from "../../../lib/ui";
  import { popupOpened } from "../../../lib/ui/popups";

  interface Props {
    title: string;
    /** its main line, in semibold, then the rest */
    main?: string;
    rest: string;
    answers: readonly string[];
    onanswer: (n: number) => void;
  }
  let { title, main = "", rest, answers, onanswer }: Props = $props();

  let dlg = $state<HTMLDialogElement>();
  let first = $state<HTMLButtonElement>();
  const last = () => onanswer(answers.length - 1);

  $effect(() => {
    const d = dlg;
    if (!d) return;
    d.showModal();
    const closed = popupOpened(d);
    first?.focus();
    return () => {
      closed();
      if (d.open) d.close();
    };
  });
</script>

<dialog
  bind:this={dlg}
  class="win dialog"
  aria-label={title}
  aria-describedby="ask-words"
  oncancel={(e) => {
    e.preventDefault();
    last();
  }}
  use:enterPresses={{ button: () => first, boxes: true }}
>
  <div class="win-bar">
    <span class="win-title">{title}</span>
    <button type="button" class="win-x" aria-label="Close" data-guide="ask-close" use:tip={"Close"} onclick={last}
      ><Icon name="close" /></button
    >
  </div>
  <div class="win-body" id="ask-words">
    {#if main}<p class="strong">{main}</p>{/if}
    <p>{rest}</p>
  </div>
  <div class="win-foot">
    <span class="grow"></span>
    {#each answers.slice(1).reverse() as answer, i (answer)}
      <button type="button" class="btn" data-guide={`ask:${answers.length - 1 - i}`} onclick={() => onanswer(answers.length - 1 - i)}
        >{answer}</button
      >
    {/each}
    <button bind:this={first} type="button" class="btn accent" data-guide="ask:0" onclick={() => onanswer(0)}
      >{answers[0]}</button
    >
  </div>
</dialog>

<style>
  dialog {
    width: 560px;
    max-width: calc(100vw - 32px);
    max-height: calc(100vh - 32px);
    padding: 0;
  }
  dialog:not([open]) {
    display: none;
  }
  dialog::backdrop {
    background: rgb(0 0 0 / 0.3);
  }
  .win-body {
    overflow-y: auto;
  }
  .win-foot {
    flex-wrap: wrap;
  }
  p {
    white-space: pre-line;
    overflow-wrap: anywhere;
  }
</style>
