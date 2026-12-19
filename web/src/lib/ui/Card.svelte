<!-- A part of a window with its heading, on the window itself (demo G: no box round it). section: the large heading
     and a hairline above it (EQ method, Your result); card: the small heading (a card's title, the graph's). -->
<script lang="ts">
  import type { Snippet } from "svelte";
  import type { DataAttributes } from "./attrs";

  interface Props extends DataAttributes {
    title?: string;
    kind?: "section" | "card";
    /** controls at the heading's right */
    tools?: Snippet;
    children?: Snippet;
  }
  let { title = "", kind = "card", tools, children, ...data }: Props = $props();
</script>

<section class={kind === "section" ? "sect" : "card"} aria-label={title || undefined} {...data}>
  {#if title || tools}
    <div class="head">
      {#if title}<h2 class={kind === "section" ? "sect-title" : "card-title"}>{title}</h2>{/if}
      {#if tools}<div class="tools">{@render tools()}</div>{/if}
    </div>
  {/if}
  {#if children}{@render children()}{/if}
</section>

<style>
  .head {
    display: flex;
    align-items: baseline;
    gap: 8px;
  }
  .head > h2 {
    flex: 1;
    min-width: 0;
  }
  .tools {
    display: flex;
    align-items: center;
    gap: 4px;
  }
  .card {
    background: var(--card);
  }
</style>
