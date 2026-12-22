<!-- A screen with a fault while it draws. -->
<script lang="ts">
  import type { ScreenProps } from "../../src/screens/main/screens";

  let { shown }: ScreenProps = $props();
  throw new Error("a fault while it draws");
</script>

{shown}
