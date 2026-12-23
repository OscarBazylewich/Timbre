<!-- Settings (EQ-SET): what a calculation and the saved files use, for the way and the app in use, each value that the
     automatic settings fill with its tag. -->
<script lang="ts">
  import { call } from "../../../lib/api";
  import { Form, type BoxRules } from "../../../lib/forms";
  import { helpOf } from "../../../lib/help";
  import { Button, Fold } from "../../../lib/ui";
  import type { Method } from "./way.svelte";
  import { canRevert, makeAuto, revertAll, sectionsOf, setBox, shownIn, tagsOf, type FormState } from "./settings-form";
  import { allowed, fitRange } from "./words";

  let { method }: { method: Method } = $props();
  const eq = $derived(method.eq);
  const guided = $derived(eq.guided);

  const form = $derived<FormState>({
    meta: eq.state,
    settings: eq.settings,
    auto: method.auto.answer,
    hand: method.seen.way === "hand",
  });
  const sections = $derived(sectionsOf(form));
  const shown = $derived(shownIn(sections, eq.settings));
  const tags = $derived({ ...tagsOf(form), ...(guided?.custom && { [guided.custom]: "yours" as const }) });
  const why = $derived.by(() => {
    if (eq.setting("auto.enabled") !== true) return {};
    return Object.fromEntries((method.auto.answer?.notes ?? []).map((n) => [n.path, n.text]));
  });

  const asks = (path: string, text: string) => ({ form: "settings" as const, path, text, settings: { ...eq.settings } });
  const rules: BoxRules = {
    typed: (path, kind, text) => call("form_typed", { ...asks(path, text), kind }),
    left: (path, kind, text) => call("form_left", { ...asks(path, text), kind }),
    step: (path, text, n) => call("form_step", { ...asks(path, text), n }),
  };

  function change(path: string, value: unknown): void {
    const changes = setBox(form, path, value);
    if (changes) eq.set(changes);
  }

  // (clicks on Revert to defaults, and on each box's "custom ↺")
  let reverts = $state(0);
  /** (a fold says so too when it is opened for the Guide) */
  function opened(open: boolean): void {
    if (guided?.settingsOpen === undefined) method.settingsOpen = open;
  }

  let boxes = $state<Form>();
  $effect(() => {
    method.wrongBox = async () => (await boxes?.wrong()) ?? null;
    return () => (method.wrongBox = null);
  });

  let tagClicks = $state.raw<Record<string, number>>({});

  function setAuto(path: string): void {
    tagClicks = { ...tagClicks, [path]: (tagClicks[path] ?? 0) + 1 };
    eq.set(makeAuto(form, path));
    void method.auto.now();
  }

  function revert(): void {
    const before = eq.settings;
    reverts++;
    eq.set(revertAll(form));
    void method.auto.now();
    eq.say("Settings reverted to defaults", { undo: () => eq.replace(before) });
  }
</script>

<div class="settings">
  <Fold
    title="Settings"
    summary={fitRange(eq.settings)}
    bind:open={() => guided?.settingsOpen ?? method.settingsOpen, opened}
    data-guide="eq-settings"
  >
    {#snippet head()}
      <Button
        disabled={!guided?.revert && !canRevert(form)}
        data-guide="eq-settings-revert"
        data-help="#auto-on"
        tooltip={helpOf("#auto-on").line}
        onclick={revert}>Revert to defaults</Button
      >
    {/snippet}
    <Form
      bind:this={boxes}
      {sections}
      texts={shown.texts}
      values={shown.values}
      {tags}
      {why}
      help={(path) => helpOf(path).line}
      allowed={(path) => allowed(eq.state.limits, path)}
      backs={(path) => reverts + (tagClicks[path] ?? 0)}
      {rules}
      onchange={change}
      onmakeauto={setAuto}
      say={(words, anchor) => eq.say(words, { anchor })}
    />
  </Fold>
</div>

<style>
  .settings {
    margin-top: 10px;
  }
  /* (the panel is narrower than a cell of the form elsewhere: its boxes start where the panel's others do) */
  .settings :global(.settings-grid) {
    padding: 0 0 4px;
  }
</style>
