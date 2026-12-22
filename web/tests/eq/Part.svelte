<!-- A part stood in for: what it was given shows. -->
<script lang="ts">
  import type { HandlesProps } from "../../src/screens/eq/layout/slots";
  let { eq, range, plot }: HandlesProps = $props();
</script>

<div data-part data-guide="part" data-range={range.join()} data-plot={plot?.className}>{eq.curves?.name ?? "no curves"}</div>
