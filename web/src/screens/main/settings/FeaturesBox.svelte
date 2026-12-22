<!-- "Features" (Select features), demo J: the selection's own list, a tick box for each feature in its part of the app,
     and in the last row whether the hidden ones use their default values. Only Custom's boxes can be used: with Simple
     or Advanced a tick would make the selection Custom, which wasn't clear. Everything applies at once. -->
<script lang="ts">
  import { helpOf } from "../../../lib/help";
  import { Check, Select } from "../../../lib/ui";
  import type { Shell } from "../shell.svelte";
  import { COLUMNS, MODES, choose, featuresOf, setDefaults, show } from "./features.svelte";
  import Frame from "./Frame.svelte";

  let { shell, onclose }: { shell: Shell; onclose: () => void } = $props();
  const f = $derived(featuresOf(shell));
  const custom = $derived(f.mode === "custom");
  const name = $derived(MODES.find((m) => m.value === f.mode)?.text ?? "");
</script>

<Frame title="Features" guide="features-box" width={720} {onclose}>
  <div class="row gap">
    <span aria-hidden="true">Features</span>
    <Select
      items={MODES}
      sort
      name="Features"
      width={130}
      value={f.mode}
      tooltip={helpOf("#features").line}
      onchoose={(mode) => choose(shell, mode)}
      data-guide="features-box-mode"
      data-help="#features"
    />
    <span class="ink2 grow words"
      >{custom ? "Tick the features to show" : `${name} shows these features. To select your own, select Custom.`}</span
    >
  </div>
  <div class="columns">
    {#each COLUMNS as column, i (i)}
      <div>
        {#each column as { part, features } (part)}
          <div class="part-of" role="group" aria-label={part}>
            <h3 class="strong">{part}</h3>
            {#each features as [key, text] (key)}
              <Check
                {text}
                disabled={!custom}
                bind:checked={() => f.shown.includes(key), (on) => show(shell, key, on)}
                tooltip={helpOf("#features").line}
                data-guide={`features-box-${key.replace("_", "-")}`}
                data-help="#features"
              />
            {/each}
          </div>
        {/each}
      </div>
    {/each}
  </div>
  <Check
    text="Hidden features use their default values"
    disabled={f.mode === "advanced"}
    bind:checked={() => f.defaults, (on) => setDefaults(shell, on)}
    tooltip={helpOf("#features-defaults").line}
    data-guide="features-box-defaults"
    data-help="#features-defaults"
  />
</Frame>

<style>
  .words {
    min-width: 220px;
  }
  .columns {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 0 28px;
  }
  .part-of {
    display: flex;
    flex-direction: column;
    margin-bottom: 14px;
  }
  .part-of:last-child {
    margin-bottom: 0;
  }
  .part-of > :global(.check) {
    min-height: 28px;
  }
</style>
