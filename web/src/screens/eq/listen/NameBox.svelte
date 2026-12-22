<!-- The name of an EQ to compare: recorded at Enter, as the box loses the keyboard, and as the window hides (Compare
     tells it then). The box shows the name as it is recorded, but not while another program has the keyboard: your
     text, its caret and Ctrl+Z stay. -->
<script lang="ts">
  import { untrack } from "svelte";
  import { Field } from "../../../lib/ui";

  interface Props {
    /** the name recorded */
    name: string;
    guide: string;
    /** a text typed: gives the name recorded for it */
    onname: (text: string) => string;
  }
  let { name, guide, onname }: Props = $props();

  let el = $state<HTMLInputElement>();
  /** The recorded name that the box showed last. */
  let was = untrack(() => name);
  const has = () => el !== undefined && document.activeElement === el;

  /** The recorded name in the box. With the focus in it, as if you typed it, so Ctrl+Z still goes back. */
  function show(to: string): void {
    was = to;
    if (!el || el.value === to) return;
    if (!has()) {
      el.value = to;
      return;
    }
    el.select();
    if (!document.execCommand?.("insertText", false, to)) el.value = to;
    el.setSelectionRange(to.length, to.length);
  }

  // (a name recorded elsewhere, or as Rust keeps it: not over what you are typing)
  $effect(() => {
    const now = name;
    untrack(() => {
      if (now === was) return;
      if (has() && el!.value !== was) was = now;
      else show(now);
    });
  });

  const record = () => {
    if (el && el.value !== was) show(onname(el.value));
  };
  /** What is typed so far is recorded; the box keeps its text for when you come back. */
  export function keep(): void {
    if (el && el.value !== was) onname(el.value);
  }
</script>

<Field
  bind:el
  value={untrack(() => name)}
  name={`Name of ${name}`}
  data-guide={guide}
  onblur={() => (document.hasFocus() ? record() : keep())}
  onkeydown={(e) => {
    if (e.key === "Enter") record();
  }}
/>
