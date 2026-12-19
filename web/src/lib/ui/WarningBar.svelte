<!-- A warning (demo J's warning bar): the warning sign (read as "Warning"), the words wrapping, its action's button at
     the right, in the warning colours. -->
<script lang="ts">
  import Icon from "./Icon.svelte";
  import type { DataAttributes } from "./attrs";

  interface Props extends DataAttributes {
    text: string;
    action?: string;
    onaction?: () => void;
  }
  let { text, action = "", onaction, ...data }: Props = $props();
</script>

<div class="infobar" {...data}>
  <Icon name="warning" said="Warning" />
  <p>{text}</p>
  {#if action}<button type="button" class="btn" onclick={() => onaction?.()}>{action}</button>{/if}
</div>
