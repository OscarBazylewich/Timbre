<!-- Make an EQ with the parts that parts.ts gives. -->
<script lang="ts">
  import Screen from "../../src/screens/eq/layout/Screen.svelte";
  import type { ScreenProps } from "../../src/screens/main/screens";
  import { stand } from "./parts";
  let { shell, shown }: ScreenProps = $props();
</script>

<Screen {shell} {shown} from={stand.loaders} />
