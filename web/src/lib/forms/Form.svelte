<!-- Settings boxes in sections (forms.py's Form, in demo I's Settings grid): a semibold heading per section, then a cell
     per setting, its label above its box and its tags after it, the cells in as many columns of at least 470 px as the
     width holds. A number box is SHORT, every other box LONG, and a "from … to" pair as wide as one LONG box (a
     "from" number with a list of "to" values: the number SHORT), so the tags of the long boxes and the pairs are in
     one column. A row hides while it doesn't apply (its values kept), a section whose rows all hide hides with its
     heading, a cell can end its group's row, a note goes across the form. The automatic settings' tags: "default"
     (gray words; tooltip how it was set) or "custom ↺" (a button that hands the setting back); a pair with both values
     automatic shows one "default". Names for a screen reader: each box its label (a pair's second " (to)", the arrows
     "<label> lower" and "higher"), a tick box its own words. -->
<script lang="ts" module>
  /** Widths (px): a number box; every other box, and a "from … to" pair (forms.py's SHORT and LONG). */
  export const SHORT = 110;
  export const LONG = 360;
  /** A pair's gaps, its "to", and its first box when both are numbers (the second has the rest of LONG). */
  export const PAIR_GAP = 8;
  export const PAIR_TO = 24;
  export const PAIR_BOX = Math.floor((LONG - PAIR_TO - 2 * PAIR_GAP) / 2);
  /** A cell's least width: the columns of a form. */
  export const CELL = 470;
</script>

<script lang="ts">
  import Check from "../ui/Check.svelte";
  import Select from "../ui/Select.svelte";
  import { tip } from "../ui/tooltip";
  import { guideName } from "../api/conventions";
  import TextField from "./TextField.svelte";
  import { isNote, shows, type BoxRules, type BoxSpec, type FieldRow, type Section, type Tag } from "./types";

  interface Props {
    sections: Section[];
    /** what each box that is typed in shows for the value in use, by path */
    texts: Record<string, string>;
    /** each tick box's and drop-down's value in use, by path */
    values?: Record<string, unknown>;
    /** the automatic settings' tags, by path */
    tags?: Record<string, Tag>;
    /** how each default value was set: its "default"'s tooltip, by path */
    why?: Record<string, string>;
    /** a box's Help line: the first line of its tooltip */
    help?: (path: string) => string;
    /** a box's limits in words ("Allowed: 20 to 20000 Hz"), or "" */
    allowed?: (path: string) => string;
    /** a box's count of clicks that put it back to its default: they win over what you typed */
    backs?: (path: string) => number;
    rules: BoxRules;
    /** a value you set (a valid one) */
    onchange: (path: string, value: unknown) => void;
    /** "custom ↺" clicked: the setting back to its automatic value */
    onmakeauto?: (path: string) => void;
    /** words for the page's message (a wrong value's reason, "Adjusted to …") about `box`, which you have left by then */
    say: (words: string, box?: HTMLElement) => void;
  }
  let {
    sections,
    texts,
    values = {},
    tags = {},
    why = {},
    help = () => "",
    allowed = () => "",
    backs = () => 0,
    rules,
    onchange,
    onmakeauto,
    say,
  }: Props = $props();

  const fields: Record<string, TextField | undefined> = $state({});
  const inputs: Record<string, HTMLInputElement | undefined> = $state({});
  const combos: Record<string, HTMLElement | undefined> = $state({});
  const tagEls: Record<string, HTMLElement | undefined> = $state({});

  /** Each cell's and heading's place: shown or not, and whether a cell starts a row (the one before ended its row). */
  const layout = $derived.by(() =>
    sections.map((sec) => {
      const showing = sec.rows.map((r) => shows(r));
      const hidden = sec.rows.length > 0 && sec.rows.every((r) => r.show !== undefined) && !showing.some(Boolean);
      let ended = false;
      const starts = sec.rows.map((r, i) => {
        if (!showing[i]) return false;
        const s = ended;
        ended = !isNote(r) && Boolean(r.endsRow);
        return s;
      });
      return { hidden, showing, starts };
    }),
  );

  function tooltipOf(path: string): string {
    return [help(path), allowed(path)].filter(Boolean).join("\n");
  }

  /** A tick box's description for a screen reader: its tooltip, as a box's (its tooltip is on its words). */
  function described(path: string): Record<string, string> {
    const t = tooltipOf(path);
    return t ? { "aria-description": t } : {};
  }

  function widths(specs: BoxSpec[]): number[] {
    if (specs.length === 1) return [specs[0].kind === "num" ? SHORT : LONG];
    const first = specs[0].kind === "num" && specs[1].kind !== "num" ? SHORT : PAIR_BOX;
    return [first, LONG - first - PAIR_TO - 2 * PAIR_GAP];
  }

  function nameOf(row: FieldRow, i: number): string {
    return (row.label.trim() || row.boxes[i].path) + (i ? " (to)" : "");
  }

  function tagOf(path: string): Tag {
    return tags[path] ?? null;
  }

  /** Does the tag of a row's box `i` show? A pair with both values automatic shows one "default", the second's. */
  function tagShows(row: FieldRow, i: number): boolean {
    const state = tagOf(row.boxes[i].path);
    if (!state) return false;
    return !(i === 0 && row.boxes.length === 2 && state === "auto" && tagOf(row.boxes[1].path) === "auto");
  }

  // (a tag with the focus that goes or turns gray, after Tab and Space on "custom ↺": the box beside it gets the focus
  // first. Qt gave it to the next setting in the page's order and the page scrolled there; a browser drops it to the
  // page. Decided before the tag changes, while it still has the focus)
  let tagsBefore: Record<string, Tag> = {};
  $effect.pre(() => {
    const now: Record<string, Tag> = {};
    for (const sec of sections) for (const row of sec.rows) if (!isNote(row)) for (const b of row.boxes) now[b.path] = tagOf(b.path);
    for (const [path, state] of Object.entries(now)) {
      const el = tagEls[path];
      if (tagsBefore[path] === "yours" && state !== "yours" && el && document.activeElement === el) {
        const field = fields[path];
        if (field) field.focusFromTag();
        else (inputs[path] ?? combos[path])?.focus();
      }
    }
    tagsBefore = now;
  });

  /** The first box with a wrong text, and why it is wrong; null: none in a row that shows. */
  export async function wrong(): Promise<{ box: HTMLElement; words: string } | null> {
    for (const [s, sec] of sections.entries()) {
      for (const [r, row] of sec.rows.entries()) {
        if (isNote(row) || layout[s]?.hidden || !layout[s]?.showing[r]) continue;
        for (const { path } of row.boxes) {
          const words = await fields[path]?.wrong();
          const box = inputs[path];
          if (words && box) return { box, words };
        }
      }
    }
    return null;
  }

  function makeAuto(path: string): void {
    if (tagOf(path) === "yours") onmakeauto?.(path);
  }

  function choices(spec: BoxSpec) {
    const list = spec.choices ?? [];
    const v = values[spec.path];
    // (a value the list doesn't have shows as it is, not as the first choice)
    return v === undefined || v === null || list.some((c) => c.value === v) ? list : [...list, { value: v, text: String(v) }];
  }
</script>

<div class="settings-grid">
  {#each sections as sec, s (s)}
    {#if sec.title}<h3 class="head" hidden={layout[s]?.hidden}>{sec.title}</h3>{/if}
    {#each sec.rows as row, r (isNote(row) ? `note:${r}:${row.note}` : row.boxes.map((b) => b.path).join("|"))}
      {@const shown = !layout[s]?.hidden && layout[s]?.showing[r]}
      {#if isNote(row)}
        <p class="note ink2" hidden={!shown}>{row.note}</p>
      {:else}
        {@const w = widths(row.boxes)}
        <div class={["field", row.wide && "wide", layout[s]?.starts[r] && "starts-row"]} hidden={!shown}>
          {#if row.label || row.boxes.some((b) => b.kind !== "check")}
            <span class="label" use:tip={help(row.boxes[0].path)}>{row.label}</span>
          {/if}
          <div class={["boxes", row.boxes.length === 2 && "pair", row.boxes.every((b) => b.kind === "check") && "tick"]}>
            <span class="box-row">
              {#each row.boxes as spec, i (spec.path)}
                {#if i}<span class="to">to</span>{/if}
                {#if spec.kind === "check"}
                  <Check
                    bind:el={inputs[spec.path]}
                    checked={Boolean(values[spec.path])}
                    text={spec.text ?? ""}
                    tooltip={tooltipOf(spec.path) || undefined}
                    {...described(spec.path)}
                    data-guide={guideName("box", spec.path)}
                    data-help={spec.path}
                    onchange={(e) => onchange(spec.path, e.currentTarget.checked)}
                  />
                {:else if spec.kind === "choice"}
                  <Select
                    bind:el={combos[spec.path]}
                    items={choices(spec)}
                    value={values[spec.path] ?? null}
                    sort
                    name={nameOf(row, i)}
                    width={w[i]}
                    placeholder={spec.placeholder ?? ""}
                    tooltip={tooltipOf(spec.path) || undefined}
                    data-guide={guideName("box", spec.path)}
                    data-help={spec.path}
                    onchoose={(v) => onchange(spec.path, v)}
                  />
                {:else}
                  <TextField
                    bind:this={fields[spec.path]}
                    bind:el={inputs[spec.path]}
                    path={spec.path}
                    kind={spec.kind}
                    name={nameOf(row, i)}
                    text={texts[spec.path] ?? ""}
                    tag={tagOf(spec.path)}
                    width={w[i]}
                    placeholder={spec.placeholder}
                    tooltip={tooltipOf(spec.path)}
                    steps={spec.steps}
                    arrows={spec.arrows}
                    back={backs(spec.path)}
                    {rules}
                    {onchange}
                    say={(words) => say(words, inputs[spec.path])}
                  />
                {/if}
              {/each}
            </span>
            <span class="tags">
              {#each row.boxes as spec, i (spec.path)}
                {#if tagShows(row, i)}
                  {#if tagOf(spec.path) === "yours"}
                    <button
                      bind:this={tagEls[spec.path]}
                      type="button"
                      class="custom-tag"
                      data-guide={guideName("box-tag", spec.path)}
                      use:tip={"Click to revert to default"}
                      onmousedown={(e) => e.preventDefault()}
                      onclick={() => makeAuto(spec.path)}>custom ↺</button
                    >
                  {:else}
                    <span
                      bind:this={tagEls[spec.path]}
                      class="default-tag"
                      data-guide={guideName("box-tag", spec.path)}
                      use:tip={why[spec.path] || "Edit to make it custom"}>default</span
                    >
                  {/if}
                {/if}
              {/each}
            </span>
          </div>
          {#if row.under}{@render row.under()}{/if}
        </div>
      {/if}
    {/each}
  {/each}
</div>

<style>
  .settings-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(100%, 470px), 1fr));
    column-gap: 24px;
    align-items: start;
    padding: 0 0 4px 20px;
  }
  .head {
    grid-column: 1 / -1;
    font-weight: 600;
    margin: 12px 0 4px;
  }
  .head:first-child {
    margin-top: 8px;
  }
  .field {
    min-width: 0;
    margin-bottom: 8px;
  }
  .field.wide,
  .note {
    grid-column: 1 / -1;
  }
  .field.starts-row {
    grid-column-start: 1;
  }
  .note {
    margin-bottom: 8px;
  }
  .label {
    display: block;
    margin-bottom: 4px;
    color: var(--ink2);
  }
  /* (the boxes keep their widths and their tags stay right after them, in the tags' column, in any cell that holds a
     long box and a tag: a pair's second tag goes under its first when the cell has no room for both (1.7.17 widened
     such a cell instead, which a grid's columns can't). With no room for one tag the tags go under the boxes; only a
     cell narrower than its boxes makes them narrower, as in demo I's side panel) */
  .boxes {
    --tag-h: 22px;
    --tag-pad: 6px;
    display: flex;
    flex-wrap: wrap;
    align-items: flex-start;
    gap: 4px 12px;
  }
  .box-row {
    display: inline-flex;
    flex: 0 1 auto;
    align-items: center;
    min-width: 0;
  }
  .pair > .box-row {
    gap: 8px;
  }
  .to {
    flex: none;
    width: 24px;
    text-align: center;
  }
  .tags {
    flex: 1 1 0;
    min-width: min-content;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    column-gap: 6px;
    /* (the first tag in the middle of its boxes' line and a second under it, so the boxes stay where the other
       cells' are; each tag's words 12 px after the boxes, as demo I's "default", its fill and ring in that gap) */
    padding-top: calc((var(--ctl-h) - var(--tag-h)) / 2);
    margin-left: calc(-1 * var(--tag-pad));
    white-space: nowrap;
  }
  .tags:empty {
    display: none;
  }
  .tick {
    align-items: center;
  }
  .tick > .tags {
    padding-top: 0;
  }
  /* (its words where "custom ↺"'s are, as with 1.7.17's one tag button: the tags' words in one column) */
  .default-tag {
    padding: 0 var(--tag-pad);
    line-height: var(--tag-h);
  }
  .custom-tag {
    height: var(--tag-h);
    padding: 0 var(--tag-pad);
    border: 0;
    border-radius: 11px;
    background: none;
    color: var(--accent-text);
    font: inherit;
    font-size: 11px;
    cursor: default;
  }
  .custom-tag:hover {
    background: var(--field-hover);
  }
  [hidden] {
    display: none;
  }
</style>
