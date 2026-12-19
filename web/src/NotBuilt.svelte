<!-- The place of a window's screen until it is built (development only: every window has its screen in a release). -->
<script lang="ts">
  let { label }: { label: string } = $props();
</script>

<main class="not-built">
  <p class="muted">The window "{label}" isn't built yet.</p>
</main>

<style>
  .not-built {
    display: grid;
    place-items: center;
    height: 100%;
  }
</style>
