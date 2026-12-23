<!-- A settings box that is typed in (forms.py's Field: a number, a list of whole numbers, a list of numbers). Its text
     is the value in use, never written over what you are typing; Rust checks what you type (a wrong value: the box red,
     its reason as its tooltip, not used; the reason is said at Enter and as you leave the box, not while you type: the
     first keys of a right value are often a wrong one), moves a value past a limit to the limit as you leave the box
     ("Adjusted to …", said), and steps a number box at ↑ ↓, the wheel (only while the box has the focus, and not after
     you typed in it: turned then to scroll on, it changed the number) and its two small arrows. A click that puts the
     value back to its default (`back`) wins over what you typed. -->
<script lang="ts">
  import { untrack } from "svelte";
  import Field from "../ui/Field.svelte";
  import NumberBox from "../ui/NumberBox.svelte";
  import { studioError } from "../api/errors";
  import { guideName } from "../api/conventions";
  import { turns } from "./turns";
  import type { BoxKind, BoxRules, Tag } from "./types";

  interface Props {
    path: string;
    kind: BoxKind;
    /** its screen-reader name */
    name: string;
    /** what it shows for the value in use */
    text: string;
    tag?: Tag;
    width?: number;
    placeholder?: string;
    /** its Help line and its limits */
    tooltip?: string;
    steps?: boolean;
    arrows?: boolean;
    /** Another number: a click put the value back to its default, and your words go, also while you type. */
    back?: number;
    rules: BoxRules;
    onchange: (path: string, value: unknown) => void;
    say: (words: string) => void;
    el?: HTMLInputElement;
  }
  let {
    path,
    kind,
    name,
    text,
    tag,
    width,
    placeholder = "",
    tooltip = "",
    steps = false,
    arrows = false,
    back = 0,
    rules,
    onchange,
    say,
    el = $bindable(),
  }: Props = $props();

  let bad = $state("");
  const stepping = $derived(steps || arrows);
  // (the box got the focus from its tag and wasn't typed in since: it shows each new value, the automatic one that
  // comes after a "custom ↺" too)
  let fromTag = false;
  /** What is in the box is what you typed: the wheel scrolls the page until you step the number, click in the box again
   * or leave it. */
  let typing = false;
  const inTurn = turns((e) => say(studioError(e, "").words));

  function editing(): boolean {
    return el !== undefined && document.activeElement === el;
  }

  /** `t` in the box; not while you type in it, unless `force`. */
  function show(t: string, force = false): void {
    if (!el) return;
    if (!editing()) fromTag = false;
    else if (!fromTag && !force) return;
    el.value = t;
    // (a list longer than its box shows its start)
    if (!editing()) el.setSelectionRange(0, 0);
    bad = "";
    typing = false;
  }

  /** Why the text in the box is wrong, or "". Asked again: the other box of its pair can have changed since, and a text
   * that is right by now is used. */
  export async function wrong(): Promise<string> {
    if (bad) await check();
    return bad;
  }

  /** The focus from the tag beside the box, which is going: the box shows each new value until you type in it. */
  export function focusFromTag(): void {
    fromTag = true;
    el?.focus();
  }

  $effect(() => {
    const t = text;
    untrack(() => show(t));
  });

  // (your value made automatic: the box shows the value in use, also with the caret in it. A click on "custom ↺"
  // leaves the focus in the box, which kept your value under "default", and your next key made it yours again)
  let tagBefore: Tag = untrack(() => tag);
  $effect(() => {
    const now = tag;
    untrack(() => {
      if (tagBefore === "yours" && now !== "yours") {
        if (editing()) fromTag = true;
        show(text, true);
      }
      tagBefore = now;
    });
  });

  let seen = untrack(() => back);
  $effect(() => {
    if (back === seen) return;
    seen = back;
    untrack(() => {
      if (editing()) fromTag = true;
      show(text, true);
    });
  });

  /** Rust's answer to your words, in its turn; null when they went meanwhile (`back`). */
  async function answer<T>(asked: number, ask: () => Promise<T>): Promise<T | null> {
    const a = await ask();
    return asked === back ? a : null;
  }

  function typed(): void {
    fromTag = false;
    typing = true;
    void check();
  }

  function check(): Promise<void> {
    const [t, asked] = [el?.value ?? "", back];
    return inTurn(async () => {
      const a = await answer(asked, () => rules.typed(path, kind, t));
      if (!a) return;
      bad = a.do === "bad" ? a.words : "";
      if (a.do === "use") onchange(path, a.value);
    });
  }

  function leave(): void {
    void wrong();
    const [t, asked] = [el?.value ?? "", back];
    void inTurn(async () => {
      const a = await answer(asked, () => rules.left(path, kind, t));
      if (!a) return;
      if (a.value !== null && a.value !== undefined) onchange(path, a.value);
      if (a.show !== null) show(a.show);
      // (a value that came while you typed, or yours as Rust writes it: shown now that the caret is elsewhere. A wrong
      // text stays, red, so you see what was refused)
      else if (!bad && el && el.value !== text) show(text);
      if (a.say) say(a.say);
      else if (bad) say(bad);
    });
  }

  function step(n: 1 | -1): void {
    typing = false;
    const [t, asked] = [el?.value ?? "", back];
    void inTurn(async () => {
      const a = await answer(asked, () => rules.step(path, t, n));
      if (!a || a.do === "nothing" || !el) return;
      if (a.do === "show_in_use") return show(a.text, true);
      el.value = a.text;
      bad = "";
      onchange(path, a.value);
    });
  }

  function keydown(e: KeyboardEvent): void {
    // (Enter is the box's own while you type in it: it ends the edit, as Qt's editingFinished)
    if (e.key === "Enter") return leave();
    if (!stepping || e.altKey || e.ctrlKey || e.metaKey || (e.key !== "ArrowUp" && e.key !== "ArrowDown")) return;
    e.preventDefault();
    step(e.key === "ArrowUp" ? 1 : -1);
  }

  function wheel(e: WheelEvent): void {
    if (!stepping || !editing() || typing) return; // (the page scrolls by: no value changes under the pointer)
    e.preventDefault();
    if (e.deltaY) step(e.deltaY < 0 ? 1 : -1);
  }

  const boxProps = $derived({
    name,
    placeholder,
    bad,
    tooltip,
    width,
    "data-guide": guideName("box", path),
    "data-help": path,
    oninput: typed,
    onkeydown: keydown,
    onblur: () => {
      // (a click in the box later is no focus from its tag; another window in front leaves the focus in the box)
      if (!editing()) fromTag = typing = false;
      leave();
    },
    onpointerdown: () => (typing = false),
    onwheel: wheel,
  });
</script>

{#if kind === "num"}
  <NumberBox bind:el {...boxProps} {arrows} onstep={(n) => step(n)} />
{:else}
  <Field bind:el {...boxProps} />
{/if}
