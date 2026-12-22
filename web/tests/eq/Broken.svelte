<!-- A part that can't be drawn. -->
<script lang="ts">
  import type { PartProps } from "../../src/screens/eq/layout/slots";
  let { eq }: PartProps = $props();
  const broken = () => {
    throw new Error(`a fault with ${eq.inputs.targets.length} targets`);
  };
</script>

{broken()}
