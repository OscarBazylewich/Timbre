<!-- One gray line in the middle of an empty list or table: it goes when the first row comes, and comes back with no
     rows. Put it inside the list's box (class "has-empty" on the box). -->
<script lang="ts">
  let { rows, text }: { rows: number; text: string } = $props();
</script>

{#if rows === 0 && text}
  <div class="empty" data-empty>{text}</div>
{/if}
