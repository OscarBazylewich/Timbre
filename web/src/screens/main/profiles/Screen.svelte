<!-- Profiles (SH-PR, demo I's Profiles): Import EQ files and Open the profiles folder, then the table: each profile's
     name, its EQ, the devices that have it, the file it came from, and its Edit, Rename and Delete. A click or ↑ ↓ Home
     End choose a row; a double-click on a name, or F2, renames it in its place. -->
<script lang="ts">
  import { onMount } from "svelte";
  import type { ProfileRow } from "../../../lib/api/types/ProfileRow.gen";
  import { Button, Dialog, EmptyText } from "../../../lib/ui";
  import { newId } from "../../../lib/ui/dom";
  import Cut from "../devices/Cut.svelte";
  import type { ScreenProps } from "../screens";
  import { notOpened } from "../shell.svelte";
  import { IMPORT } from "./import";
  import { Profiles } from "./profiles.svelte";

  let { shell }: ScreenProps = $props();
  // svelte-ignore state_referenced_locally
  const profiles = new Profiles(shell); // (the window has one shell)
  const id = newId("profiles");
  const rows = $derived(profiles.rows ?? []);
  const at = $derived(rows.findIndex((r) => r.id === profiles.chosen));
  const edits = $derived(shell.app.features.shown.includes("edit_profile"));
  const question = $derived(profiles.deleting?.delete_question.split("\n\n") ?? []);

  onMount(() => profiles.start());
  $effect(() => {
    if (shell.goal?.screen !== "profiles") return;
    const profile = shell.takeGoal("profiles")?.profile;
    if (profile) profiles.choose(profile);
  });
  $effect(() => {
    if (profiles.rows) document.getElementById(`${id}-${at}`)?.scrollIntoView?.({ block: "nearest" });
  });

  function rowOf(e: Event): ProfileRow | undefined {
    const tr = (e.target as Element).closest<HTMLElement>("tbody tr");
    return tr ? rows[Number(tr.dataset.row)] : undefined;
  }

  function click(e: MouseEvent) {
    const row = rowOf(e);
    if (row) profiles.choose(row.id);
  }

  function dblclick(e: MouseEvent) {
    const row = (e.target as Element).closest("[data-name]") ? rowOf(e) : undefined;
    if (row && !profiles.typing) profiles.type(row);
  }

  function key(e: KeyboardEvent) {
    if (e.target !== e.currentTarget || e.ctrlKey || e.altKey || e.metaKey) return;
    const last = rows.length - 1;
    const to =
      e.key === "ArrowDown" ? Math.min(last, at + 1)
      : e.key === "ArrowUp" ? Math.max(0, at - 1)
      : e.key === "Home" ? 0
      : e.key === "End" ? last
      : null;
    if (to !== null) {
      if (rows[to]) profiles.choose(rows[to].id);
    } else if (e.key === "F2" && rows[at]) profiles.type(rows[at]);
    else return;
    e.preventDefault();
  }

  function typing(node: HTMLInputElement) {
    node.focus();
    node.select();
  }

  function typingKey(e: KeyboardEvent) {
    if (e.key !== "Enter" && e.key !== "Escape") return;
    e.preventDefault();
    e.stopPropagation();
    void profiles.typed(e.key === "Enter");
  }
</script>

{#if profiles.rows}
  <div class="screen profiles">
    <div class="bar">
      <Button data-guide="prof-import" onclick={() => void profiles.import()}>{IMPORT}</Button>
      <Button data-guide="prof-folder" onclick={() => profiles.openFolder()}>Open the profiles folder</Button>
    </div>
    <div class="table-wrap has-empty">
      <table
        bind:this={profiles.tableEl}
        class={["table", !rows.length && "none"]}
        role="grid"
        aria-label="Profiles"
        tabindex="0"
        aria-activedescendant={at >= 0 ? `${id}-${at}` : undefined}
        data-guide="prof-table"
        onclick={click}
        ondblclick={dblclick}
        onkeydown={key}
      >
        <thead>
          <tr>
            {#each ["Name", "EQ", "Used by", "From"] as title (title)}<th>{title}</th>{/each}
            <th aria-label="Edit, Rename and Delete"></th>
          </tr>
        </thead>
        <tbody>
          {#each rows as row, i (row.id)}
            <tr
              id={`${id}-${i}`}
              class={[i === at && "selected"]}
              aria-selected={i === at}
              data-row={i}
            >
              <td class="name" data-name>
                {#if profiles.typing?.id === row.id}
                  <input
                    class="textbox"
                    type="text"
                    maxlength="80"
                    spellcheck="false"
                    aria-label="Its name"
                    data-guide="prof-name"
                    bind:value={profiles.typing.name}
                    use:typing
                    onkeydown={typingKey}
                    onblur={() => void profiles.typed(true, false)}
                  />
                {:else}
                  <Cut words={row.name} />
                {/if}
              </td>
              <td class="eq">{row.eq}</td>
              <td><Cut words={row.used_by} /></td>
              <td><Cut words={row.from} tooltip={row.from_path} /></td>
              <td class="tools">
                {#if edits}
                  <Button
                    icon="edit"
                    tooltip={"Edit in Make an EQ\nSave changes back with Use on device › Update"}
                    name={`Edit ${row.name} in Make an EQ`}
                    data-guide={`prof-edit:${row.id}`}
                    data-help="#prof-edit"
                    onclick={() => profiles.edit(row)}
                  />
                {/if}
                <Button
                  icon="rename"
                  tooltip="Rename"
                  name={`Rename ${row.name}`}
                  data-guide={`prof-rename:${row.id}`}
                  onclick={() => void profiles.rename(row)}
                />
                <Button
                  icon="delete"
                  tooltip="Delete profile, its file, and remove from all devices"
                  name={`Delete ${row.name}`}
                  data-guide={`prof-delete:${row.id}`}
                  onclick={() => (profiles.deleting = row)}
                />
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
      <EmptyText
        rows={rows.length}
        text="No profiles yet. Click Import EQ files, or create one in Make an EQ and click Use on device."
      />
    </div>
  </div>
{:else if profiles.error !== null}
  <p class="middle muted" role="alert">{notOpened(shell.name("profiles"), profiles.error, shell.log)}</p>
{/if}

<Dialog
  open={profiles.deleting !== null}
  title="Delete"
  verb="Delete"
  danger
  width={440}
  onverb={() => void profiles.delete()}
  oncancel={() => (profiles.deleting = null)}
>
  <p class="question">{question[0]}</p>
  {#if question[1]}<p class="ink2 also">{question[1]}</p>{/if}
</Dialog>

<style>
  .profiles {
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }
  .bar {
    display: flex;
    flex: none;
    flex-wrap: wrap;
    gap: 6px;
    margin-bottom: var(--s3);
  }
  .table-wrap {
    flex: 1;
    min-height: 0;
    overflow: hidden auto;
    container-type: inline-size;
  }
  /* (SH-PR-04: Name and From share the room; EQ as wide as its words; Used by too, up to 30 %) */
  .table {
    display: grid;
    grid-template-columns: minmax(150px, 1fr) max-content fit-content(30%) minmax(72px, 1fr) max-content;
  }
  .none {
    grid-template-columns: 2fr 1fr 1fr 1fr 16px;
  }
  .eq {
    white-space: normal;
    line-height: 18px;
  }
  /* (with less room, "(file missing)" goes under the EQ's words, and Used by keeps a column that says something) */
  @container (max-width: 800px) {
    .table {
      grid-template-columns: minmax(150px, 1fr) 200px fit-content(30%) minmax(72px, 1fr) max-content;
    }
  }
  .table:focus {
    outline: none;
  }
  thead,
  tbody,
  tr {
    display: grid;
    grid-column: 1 / -1;
    grid-template-columns: subgrid;
  }
  th,
  td {
    display: flex;
    align-items: center;
    min-width: 0;
  }
  thead {
    position: sticky;
    top: 0;
    z-index: 1;
    background: var(--bg);
  }
  /* (a row chosen with the keys scrolls in under the headings) */
  tbody > tr {
    scroll-margin-top: 36px;
  }
  td > :global(.cut) {
    flex: 1;
  }
  .name {
    font-weight: 500;
  }
  .name > input {
    flex: 1;
    /* (the words stay where the name was) */
    margin: 0 0 0 -8px;
    padding-left: 7px;
  }
  .tools {
    justify-content: flex-end;
    gap: 0;
  }
  .tools > :global(.btn:not(:hover)) {
    color: var(--muted);
  }
  .question {
    font-weight: 600;
  }
  .question,
  .also {
    overflow-wrap: anywhere;
  }
  @media (forced-colors: active) {
    .selected .tools > :global(.btn) {
      color: HighlightText;
      border-color: HighlightText;
      background: Highlight;
      forced-color-adjust: none;
    }
  }
</style>
