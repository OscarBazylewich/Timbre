<!-- A hotkey's box (SH-SE-04): press a key combination and it is the hotkey; its ✕ means no hotkey. The first key
     pressed empties the box, which is no change: with only modifiers pressed, or a key that can't be a hotkey, the key
     before comes back. A whole key is said once, when it is let go (registered while it is held, it would run at
     once) or when the box loses the focus. F1 is a key like any other here: Help doesn't open (SH-HG-03). Tab and
     Shift+Tab move on. -->
<script lang="ts">
  import { Icon, tip } from "../../../lib/ui";
  import type { DataAttributes } from "../../../lib/ui/attrs";
  import { keyText, layoutNow, type Layout } from "./keys";

  interface Props extends DataAttributes {
    /** the key saved ("": none) */
    value: string;
    name: string;
    tooltip?: string;
    /** the new key ("": none); it answers when Rust has said which key it kept */
    onkey: (text: string) => Promise<unknown>;
  }
  let { value, name, tooltip, onkey, ...data }: Props = $props();

  /** What the box shows while a key is typed, and until its answer is in (null: the key saved). */
  let typed = $state<string | null>(null);
  let whole = false;
  let layout: Layout | null = null;
  let saying = 0;
  let last: Promise<unknown> = Promise.resolve();
  /** The keys said that Rust hasn't answered yet, the newest last. */
  const said: string[] = [];

  async function say(text: string) {
    const mine = ++saying;
    whole = false;
    typed = text;
    if (text !== (said.at(-1) ?? value)) {
      said.push(text);
      last = last.then(() => onkey(text));
      await last;
      said.shift();
    } else await last;
    if (mine === saying) typed = null;
  }

  const away = (e: KeyboardEvent) => e.key === "Tab" && !e.ctrlKey && !e.altKey && !e.metaKey;

  function keydown(e: KeyboardEvent) {
    if (away(e)) return;
    e.preventDefault();
    e.stopPropagation();
    if (e.repeat) return;
    saying++;
    const text = keyText(e, layout);
    if (text) {
      typed = text;
      whole = true;
    } else if (!whole) typed = "";
  }

  function keyup(e: KeyboardEvent) {
    if (away(e)) return;
    e.preventDefault();
    // (Print Screen comes only as it is let go)
    const print = e.keyCode === 0x2c ? keyText(e, layout) : "";
    if (print || whole) void say(print || (typed ?? ""));
    else if (typed === "" && !(e.ctrlKey || e.altKey || e.shiftKey || e.metaKey)) typed = null;
  }

  function left() {
    if (whole) void say(typed ?? "");
    else if (typed === "") typed = null;
  }

  const shown = $derived(typed ?? value);
</script>

<span class="keybox">
  <input
    class="textbox"
    type="text"
    readonly
    value={shown}
    aria-label={name}
    spellcheck="false"
    use:tip={tooltip}
    onfocus={async () => (layout = await layoutNow())}
    onkeydown={keydown}
    onkeyup={keyup}
    onblur={left}
    {...data}
  />
  {#if shown}
    <button type="button" class="clear" aria-label="Clear" tabindex="-1" onclick={() => void say("")}
      ><Icon name="close" /></button
    >
  {/if}
</span>

<style>
  .keybox {
    position: relative;
    display: block;
    width: 220px;
    max-width: 100%;
  }
  .textbox {
    width: 100%;
    padding-right: 32px;
    cursor: default;
  }
  .clear {
    position: absolute;
    right: 8px;
    top: calc(50% - 9px);
    display: grid;
    place-items: center;
    width: 18px;
    height: 18px;
    padding: 0;
    border: 0;
    border-radius: 50%;
    background: none;
    color: var(--muted);
  }
  .clear:hover {
    background: var(--field-hover);
    color: var(--ink);
  }
  .clear > :global(svg.i) {
    width: 10px;
    height: 10px;
  }
</style>
