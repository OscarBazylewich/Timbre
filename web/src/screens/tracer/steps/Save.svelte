<!-- 3 Save: the curves' name and points, what the graph shows, and where they go: into the app or to .txt files. -->
<script lang="ts">
  import { helpOf } from "../../../lib/help";
  import Button from "../../../lib/ui/Button.svelte";
  import Select from "../../../lib/ui/Select.svelte";
  import { newId } from "../../../lib/ui/dom";
  import type { Tracer } from "../tracer.svelte";
  import LongSelect from "../../../lib/ui/LongSelect.svelte";
  import Tag from "./Tag.svelte";
  import TypedBox from "./TypedBox.svelte";
  import { addTargetLine, saveTxt } from "./save";
  import { leave, rangeTip, set } from "./values";

  let { tracer }: { tracer: Tracer } = $props();
  const s = $derived(tracer.state);
  const save = $derived(s && { ...s.save, ...tracer.staged?.save });
  const what = newId("trace-what");
  const PPO = [12, 24, 48, 96].map((n) => ({ text: String(n), value: n }));
</script>

{#snippet range(key: "fmin" | "fmax", name: string)}
  {#if s}
    <span class="end">
      <TypedBox
        value={s.values[key]}
        rev={s.rev}
        typed={(text) => set(tracer, key, text)}
        left={(text) => leave(tracer, key, text)}
        back={tracer.backs(key)}
        {name}
        width={64}
        tooltip={rangeTip("#tr-fmin", s.values.allowed_save)}
        data-guide={`trace-${key}`}
        data-help="#tr-fmin"
      />
      <Tag {tracer} of={key} />
    </span>
  {/if}
{/snippet}

{#if s && save}
  <div class="t-form">
    <span class="ink2">Name</span>
    <TypedBox
      value={s.values.name}
      rev={s.rev}
      typed={(text) => set(tracer, "name", text)}
      name="Name"
      tooltip={helpOf("#tr-name").line}
      data-guide="trace-name"
      data-help="#tr-name"
    />
    <span class="ink2">Points per octave</span>
    <span class="line">
      <Select
        name="Points per octave"
        items={PPO}
        value={s.values.ppo}
        width={90}
        tooltip={helpOf("#tr-ppo").line}
        onchoose={(ppo) => set(tracer, "ppo", ppo)}
        data-guide="trace-ppo"
        data-help="#tr-ppo"
      />
      <Tag {tracer} of="ppo" />
    </span>
    <span class="ink2">The graph shows</span>
    <LongSelect
      name="The graph shows"
      choices={save.choices}
      value={save.shows}
      tooltip={helpOf("#tr-shows").line}
      onchoose={(shows) => set(tracer, "shows", shows)}
      data-guide="trace-shows"
      data-help="#tr-shows"
    />
    {#if save.from_target}
      <span class="ink2">Target of the graph</span>
      <LongSelect
        name="Target of the graph"
        choices={save.targets}
        value={save.comp}
        placeholder={save.no_target}
        disabled={!save.targets.length}
        tooltip={helpOf("#tr-comp").line}
        onchoose={(comp) => set(tracer, "comp", comp)}
        data-guide="trace-comp"
        data-help="#tr-comp"
      />
    {/if}
    <span class="ink2" class:top={s.tags.fmin.shown}>Save from (Hz)</span>
    <span class="line range" class:two={s.tags.fmin.shown}>
      {@render range("fmin", "Save from (Hz)")}
      <span class="ink2">to</span>
      {@render range("fmax", "Save to (Hz)")}
    </span>
  </div>
  <div class="row gap adds">
    <Button
      kind="accent"
      icon="add"
      disabled={!tracer.hasPicture}
      aria-describedby={what}
      data-guide="trace-add"
      onclick={(e) => tracer.go("trace_add", {}, { at: e.currentTarget })}>{save.add}</Button
    >
    <Button
      icon="save"
      disabled={!tracer.hasPicture}
      data-guide="trace-save-txt"
      onclick={(e) => saveTxt(tracer, e.currentTarget)}>Save .txt</Button
    >
  </div>
  <p class="note ink2 small" id={what} data-guide="trace-what">{save.what}</p>
  {#if save.target_line !== null}
    <div class="line-row">
      <Button
        icon="add"
        tooltip={helpOf("#tr-target-line").line}
        disabled={!tracer.hasPicture}
        data-guide="trace-target-line"
        data-help="#tr-target-line"
        onclick={(e) => addTargetLine(tracer, e.currentTarget)}>Add the target line as target</Button
      >
    </div>
  {/if}
  {#if save.note}<p class="note small" role="status" data-guide="trace-note">{save.note}</p>{/if}
{/if}

<style>
  .t-form {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr);
    gap: 10px 14px;
    align-items: center;
  }
  .t-form > .ink2 {
    white-space: nowrap;
  }
  .t-form > :global(.textbox) {
    width: 100%;
  }
  .line {
    display: flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
  }
  .end {
    display: flex;
    align-items: center;
    gap: 4px;
  }
  .end :global(.textbox) {
    flex: none;
  }
  /* (no room for two tags beside their boxes: each under its own) */
  .range.two {
    align-items: flex-start;
  }
  .two > .end {
    flex-direction: column;
    align-items: flex-start;
    gap: 2px;
  }
  .t-form > .top {
    align-self: start;
  }
  .two > .ink2,
  .t-form > .top {
    line-height: var(--ctl-h);
  }
  .adds {
    margin-top: 16px;
  }
  .note {
    margin-top: 10px;
    overflow-wrap: anywhere;
    white-space: pre-line;
  }
  .line-row {
    margin-top: 12px;
  }
</style>
