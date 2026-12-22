<!-- The name of an EQ to compare: recorded at Enter and as you leave the box, which shows the name as it is recorded
     then. Your text, its caret and Ctrl+Z stay otherwise: also while another program has the focus. -->
<script lang="ts" module>
  /** A mouse button is down: what a click is on must not move under it. */
  let down = false;
  const waiting = new Set<() => void>();
  const release = () => {
    down = false;
    for (const go of waiting) go();
    waiting.clear();
  };
  if (typeof window !== "undefined") {
    window.addEventListener("pointerdown", () => (down = true), true);
    // (a click comes after its pointerup)
    for (const type of ["pointerup", "pointercancel"]) window.addEventListener(type, () => setTimeout(release), true);
  }
  const whenUp = (go: () => void) => (down ? void waiting.add(go) : go());
</script>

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
  function leave(): void {
    // (another program: the box keeps its text for when you come back)
    if (document.hasFocus()) whenUp(record);
  }
</script>

<Field
  bind:el
  value={untrack(() => name)}
  name={`Name of ${name}`}
  data-guide={guide}
  onblur={leave}
  onkeydown={(e) => {
    if (e.key === "Enter") record();
  }}
/>
