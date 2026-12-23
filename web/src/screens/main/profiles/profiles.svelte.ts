// What Profiles shows and does (ui\profiles_screen.py): the table as sw_profiles gives it, the chosen row, a name
// typed in its place, Rename, Delete with its question, and Edit in Make an EQ.

import { tick } from "svelte";
import { call } from "../../../lib/api";
import { fault } from "../../../lib/api/faults";
import type { ProfileRow } from "../../../lib/api/types/ProfileRow.gen";
import { boxes } from "../boxes.svelte";
import { redraws } from "../devices/redraws";
import { wordsOf, type Shell } from "../shell.svelte";
import { importFiles } from "./import";
import { askProfileName } from "./rename";

export const OPENING = "Opening profile in Make an EQ…";

export class Profiles {
  rows = $state.raw<readonly ProfileRow[] | null>(null);
  error = $state<string | null>(null);
  /** The chosen row's profile. */
  chosen = $state<string | null>(null);
  /** The profile whose name is being typed in the table, and the words typed. */
  typing = $state<{ id: string; name: string } | null>(null);
  /** The profile that Delete asks about. */
  deleting = $state.raw<ProfileRow | null>(null);
  tableEl = $state<HTMLElement>();

  #shell: Shell;
  #ended = false;
  #asked = 0;
  #newest = 0;
  /** The name typed is on its way. */
  #sending = false;

  constructor(shell: Shell) {
    this.#shell = shell;
  }

  start(): () => void {
    this.chosen =
      this.#shell.takeGoal("profiles")?.profile ?? (this.#shell.kept("profiles") as string | undefined) ?? null;
    const forget = this.#shell.keep("profiles", () => this.chosen ?? undefined);
    const follow = redraws(() => void this.refresh());
    void this.refresh();
    return () => {
      this.#ended = true;
      follow.stop();
      forget();
    };
  }

  async refresh(): Promise<void> {
    const mine = ++this.#asked;
    let rows: ProfileRow[];
    try {
      rows = await call("sw_profiles");
    } catch (e) {
      fault("Couldn't read the profiles", e);
      if (!this.rows) this.error = wordsOf(e);
      return;
    }
    if (this.#ended || mine < this.#newest) return;
    this.#newest = mine;
    this.error = null;
    const had = this.tableEl?.contains(document.activeElement);
    this.rows = rows;
    if (!rows.some((r) => r.id === this.typing?.id)) this.typing = null;
    await tick();
    // (the row with the focus went)
    if (had && !this.tableEl?.contains(document.activeElement)) this.tableEl?.focus();
  }

  choose(id: string): void {
    this.chosen = id;
  }

  async import(): Promise<void> {
    await importFiles(this.#shell);
    await this.refresh();
  }

  openFolder(): void {
    call("apo_open", { what: "profiles" }).catch((e: unknown) => boxes.say(wordsOf(e), "Open the folder"));
  }

  // -------------------------------------------------------------- its name

  /** Rename in the table: a double-click on the name, or F2. */
  type(row: ProfileRow): void {
    this.chosen = row.id;
    this.typing = { id: row.id, name: row.name };
  }

  /** The name typed is kept (Enter, or the focus elsewhere) or not (Esc). One that is refused leaves the old one. */
  async typed(keep: boolean, focus = true): Promise<void> {
    const typing = this.typing;
    if (!typing || this.#sending) return;
    if (keep && typing.name !== this.rows?.find((r) => r.id === typing.id)?.name) {
      this.#sending = true;
      await this.#rename(typing.id, typing.name);
      this.#sending = false;
    }
    this.typing = null;
    // (not from a control clicked meanwhile)
    if (focus && (this.tableEl?.contains(document.activeElement) || document.activeElement === document.body)) {
      this.tableEl?.focus();
    }
  }

  async rename(row: ProfileRow): Promise<void> {
    const name = await askProfileName(row.name);
    if (name !== null) await this.#rename(row.id, name);
  }

  async #rename(id: string, name: string): Promise<void> {
    await call("sw_rename_profile", { id, name }).catch((e: unknown) => this.#shell.say(wordsOf(e)));
    await this.refresh();
  }

  // -------------------------------------------------------------- Delete, and Edit in Make an EQ

  async delete(): Promise<void> {
    const row = this.deleting;
    this.deleting = null;
    if (!row) return;
    // (an older message's Undo would look like this delete's, which has none)
    this.#shell.say("");
    await call("sw_delete_profile", { id: row.id }).catch((e: unknown) => this.#shell.say(wordsOf(e)));
    await this.refresh();
    this.tableEl?.focus();
  }

  /** Make an EQ shown, with the profile as where it goes; it opens it as an EQ by hand once it is ready
   * (shell.takeGoal). Given up on another screen, or when Make an EQ can't open. */
  edit(row: ProfileRow): void {
    this.#shell.show("eq", { profile: row.id });
    this.#shell.whenEqOpens(
      () => {},
      OPENING,
      () => void this.#shell.takeGoal("eq"),
    );
  }
}
