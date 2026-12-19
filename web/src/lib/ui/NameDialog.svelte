<!-- A name asked for (window_parts.ask_text): the words, a box with its text chosen (an optional gray placeholder:
     an example, or what an empty box gives), an optional gray note under it, then the band (Cancel, the verb). -->
<script lang="ts">
  import Dialog from "./Dialog.svelte";
  import Field from "./Field.svelte";

  interface Props {
    title: string;
    label: string;
    text?: string;
    verb?: string;
    placeholder?: string;
    note?: string;
    done: (text: string | null) => void;
  }
  let { title, label, text = "", verb = "OK", placeholder = "", note = "", done }: Props = $props();
  let open = $state(true);
  // svelte-ignore state_referenced_locally
  let value = $state(text); // (the box's words at first; then what is typed: a dialog is made for one question)
</script>

<Dialog bind:open {title} {verb} width={420} onverb={() => done(value)} oncancel={() => done(null)}>
  <span class="label">{label}</span>
  <Field bind:value {placeholder} name={label} />
  {#if note}<p class="ink2 small">{note}</p>{/if}
</Dialog>

<style>
  .label {
    display: block;
    margin-bottom: -4px;
  }
</style>
