<script lang="ts">
  import { untrack } from "svelte";
  import type { PartProps } from "../../src/screens/eq/layout/slots";
  import { stand } from "./parts";
  let { eq }: PartProps = $props();
  untrack(() => (stand.eq = eq));
</script>
