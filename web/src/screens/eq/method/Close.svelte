<!-- Close, on the title line of Your result: an EQ made by hand off the page, back to what was there before it. -->
<script lang="ts">
  import { Button } from "../../../lib/ui";

  let { onclose }: { onclose: () => void } = $props();
</script>

<Button
  kind="quiet"
  icon="close"
  tooltip="Return to previous EQ (edits stay in the list)"
  data-guide="hand-close"
  data-help="#hand-close"
  onclick={onclose}>Close</Button
>
