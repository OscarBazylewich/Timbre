<!-- The versions to hear, one of them chosen: each marked in its curve's colour (none while a blind test hides the
     names), its key and its level in its tooltip. The arrow keys choose the next or the one before. -->
<script lang="ts">
  import { tick } from "svelte";
  import { tip } from "../../../lib/ui";
  import type { Listen } from "./listen.svelte";

  let { listen }: { listen: Listen } = $props();
  const versions = $derived(listen.versions);

  let el = $state<HTMLElement>();
  const buttonOf = (key: string) => el?.querySelector<HTMLElement>(`[data-version="${CSS.escape(key)}"]`);

  /** The focus goes with the version chosen when it was on one of them. */
  async function choose(key: string): Promise<void> {
    versions.choose(key);
    if (!el?.contains(document.activeElement)) return;
    await tick();
    buttonOf(key)?.focus();
  }

  /** Keys 1 to 9. Whether there is such a version. */
  export function chooseNumber(n: number): boolean {
    const v = versions.row[n - 1];
    if (v) void choose(v.key);
    return !!v;
  }

  const STEPS: Record<string, number> = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 };
  function key(e: KeyboardEvent, i: number): void {
    if (!(e.key in STEPS) || e.ctrlKey || e.altKey || e.metaKey) return;
    e.preventDefault();
    const next = versions.row[i + STEPS[e.key]];
    if (next) void choose(next.key);
  }

  // (a button that moves in the row, or goes, loses the focus: it goes to the same version, or to the one heard)
  $effect.pre(() => {
    void versions.row;
    const focus = document.activeElement;
    if (!el?.contains(focus)) return;
    const had = (focus as HTMLElement).dataset.version!;
    void tick().then(() => {
      if (document.activeElement === document.body) (buttonOf(had) ?? buttonOf(versions.active))?.focus();
    });
  });

  /** Which of them "…" cuts: whole in the tooltip then. */
  let cut = $state<Record<string, boolean>>({});
  function measured(node: HTMLElement, v: { key: string; label: string }) {
    let { key } = v;
    const measure = () => {
      const is = node.scrollWidth > node.clientWidth;
      if (!!cut[key] !== is) cut[key] = is;
    };
    const watch = typeof ResizeObserver === "undefined" ? null : new ResizeObserver(measure);
    watch?.observe(node);
    return {
      update(next: { key: string }) {
        key = next.key;
        measure();
      },
      destroy: () => watch?.disconnect(),
    };
  }

  function tooltip(key: string, name: string, i: number): string {
    const level = listen.sound.levels.get(key);
    const about = [
      i < 9 ? `Key ${i + 1}` : "",
      level === undefined || versions.hidden ? "" : `Level ${level.toFixed(1)} dB`,
    ];
    return [cut[key] ? name : "", about.filter(Boolean).join(" · ")].filter(Boolean).join("\n");
  }
</script>

<div class="versions" role="radiogroup" aria-label="Versions" bind:this={el}>
  {#each versions.row as v, i (v.key)}
    {@const name = versions.name(v, i)}
    {@const on = v.key === versions.seen.active}
    <button
      type="button"
      role="radio"
      class={["btn", on && "pressed", !versions.hidden && "seg"]}
      style:--seg={v.mark}
      aria-checked={on}
      tabindex={on ? 0 : -1}
      data-version={v.key}
      data-guide={`listen-version:${v.key}`}
      use:tip={tooltip(v.key, name, i)}
      onclick={() => void choose(v.key)}
      onkeydown={(e) => key(e, i)}
    >
      <span use:measured={{ key: v.key, label: name }}>{i + 1}&ensp;{name}</span>
    </button>
  {/each}
</div>

<style>
  .versions {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    min-width: 0;
  }
  .btn {
    min-width: 0;
    max-width: 240px;
  }
  .btn > span {
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .seg {
    padding-left: 9px;
    border-left: 3px solid var(--seg);
  }
  @media (forced-colors: active) {
    .seg {
      border-left-width: 4px;
      forced-color-adjust: none;
      color: ButtonText;
      background: ButtonFace;
      border-color: ButtonText ButtonText ButtonText var(--seg);
    }
    .seg.pressed {
      color: HighlightText;
      background: Highlight;
      border-color: Highlight Highlight Highlight var(--seg);
    }
  }
</style>
