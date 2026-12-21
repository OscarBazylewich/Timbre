<!-- A dialog opened from a dialog, as Set up shows a problem while it stays open (1.7.17's message box over Set up):
     G4a's Dialog, a second one in its content opened by its "Add" button, with a row of tabs that have no padding at
     their sides (flush). Wider than the second, the first shows round it. The words are a test's own. -->
<script lang="ts">
  import Dialog from "../../src/lib/ui/Dialog.svelte";

  let outer = $state(true);
  let inner = $state(false);
</script>

<Dialog bind:open={outer} title="Set up" verb="Done" onverb={() => {}} width={520}>
  <p>Equalizer APO's config.txt</p>
  <button type="button" class="btn" onclick={() => (inner = true)}>Add</button>
  <Dialog bind:open={inner} title="A problem" verb="OK" onverb={() => {}}>
    <p>It couldn't be written.</p>
    <div class="flush-row">
      <button type="button" class="flush-tab">Table</button>
      <button type="button" class="flush-tab">Sliders</button>
    </div>
  </Dialog>
</Dialog>

<style>
  p {
    margin: 0;
  }
  .btn {
    align-self: flex-start;
  }
  .flush-row {
    display: flex;
    gap: 20px;
    --tab-gap: 20px;
  }
  .flush-tab {
    height: 28px;
    padding: 0;
    border: 0;
    background: none;
    color: var(--ink);
    font: inherit;
    font-weight: 500;
  }
</style>
