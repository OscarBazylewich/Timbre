<!-- A symbol in the colour of the words it sits with (their colour on the accent, gray when off: currentColor).
     said: what a screen reader reads for it ("Warning"); without it the symbol is left out for a screen reader. -->
<script lang="ts">
  import { shapes, viewBox, type IconName } from "./icons";

  let { name, said = "", class: cls = "" }: { name: IconName; said?: string; class?: string } = $props();
</script>

<svg
  class={["i", cls]}
  viewBox={viewBox(name)}
  role={said ? "img" : undefined}
  aria-label={said || undefined}
  aria-hidden={said ? undefined : "true"}
  data-icon={name}
>
  {#each shapes(name) as s, i (i)}
    {#if s.t === "path"}
      <path d={s.d} stroke-width={s.w} />
    {:else if s.t === "circle"}
      <circle cx={s.cx} cy={s.cy} r={s.r} />
    {:else}
      <rect x={s.x} y={s.y} width={s.width} height={s.height} rx={s.rx} />
    {/if}
  {/each}
</svg>
