<!-- A screen stood in for, in the main window's tests and pictures: a heading and a control, in the demos' space. -->
<script lang="ts">
  import type { ScreenProps } from "../../src/screens/main/screens";
  import { newId } from "../../src/lib/ui/dom";
  let { shell, shown }: ScreenProps = $props();
  const name = newId("stand-in");
</script>

<div class="screen" data-stand-in={shown ? "shown" : "behind"}>
  <h2 class="sect-title">A screen of the test's</h2>
  <button type="button" class="btn" data-guide={name} onclick={() => shell.say("Done", { undo: () => {} })}>Do it</button>
</div>
