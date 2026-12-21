// The settings boxes' parts (forms.py, SH-FO-01 to 13). The rules are Rust's (eqset::forms, the main session's J5):
// a box's text read and checked as you type, moved to a limit as you leave it ("Adjusted to …"), stepped by ↑ ↓; and
// what a box shows for a value. The page keeps how a box is typed in: the keys, the wheel, the focus, never writing
// over what you type.

import type { Snippet } from "svelte";
import type { SelectItem } from "../ui/select";

/** The kinds of a box that is typed in: a number, a list of whole numbers ("4-10" or "4, 6, 8"), a list of numbers
 * (eqset::forms::BoxKind). */
export type BoxKind = "num" | "intlist" | "numlist";

/** Every kind of box: those, a tick box and a drop-down. */
export type FieldKind = BoxKind | "check" | "choice";

/** What a box does as you type (eqset::forms::Typed): red with these words, or this value used. */
export type Typed = { do: "bad"; words: string } | { do: "use"; value: unknown };

/** What a box does as you leave it (eqset::forms::Left, with `show` as the box's text): a value to use (one past a
 * limit, moved to the limit; null: none), what the box shows now (null: as it is), words to say ("Adjusted to …"). */
export interface LeftAnswer {
  value: unknown;
  show: string | null;
  say: string | null;
}

/** What a number box does at ↑ ↓, the wheel or an arrow (eqset::forms::Stepped, with show_in_use as the box's text):
 * nothing (a limit or the pair is in the way), the value in use shown again (the box held a text that isn't a
 * number), or this text shown and its value used. */
export type StepAnswer = { do: "nothing" } | { do: "show_in_use"; text: string } | { do: "use"; text: string; value: unknown };

/** Rust's rules for the boxes of a form (the screen calls its commands). */
export interface BoxRules {
  typed(path: string, kind: BoxKind, text: string): Promise<Typed>;
  left(path: string, kind: BoxKind, text: string): Promise<LeftAnswer>;
  step(path: string, text: string, n: 1 | -1): Promise<StepAnswer>;
}

/** A tag beside a box the automatic settings fill: "default", or "custom ↺" once you changed it. */
export type Tag = "auto" | "yours" | null | undefined;

/** One box of a row. */
export interface BoxSpec {
  /** the setting's dotted path ("best_fit.q_min", "scoring.band_hz.1") */
  path: string;
  kind: FieldKind;
  /** a drop-down's choices */
  choices?: SelectItem<unknown>[];
  /** a box's gray words while it is empty */
  placeholder?: string;
  /** a tick box's words */
  text?: string;
  /** ↑ ↓ and the wheel (while the box has the focus) step it: a number box */
  steps?: boolean;
  /** and two small arrows at its right (Adjust the target's boxes) */
  arrows?: boolean;
}

/** A setting's cell: its label above its box (two boxes: a "from … to" pair), its tags after them. */
export interface FieldRow {
  /** "" for tick boxes with no label above them */
  label: string;
  boxes: [BoxSpec] | [BoxSpec, BoxSpec];
  /** shows only while this is true (a row that doesn't apply) */
  show?: boolean | (() => boolean);
  /** the last of a group: the next cell starts a row */
  endsRow?: boolean;
  /** as wide as the whole form */
  wide?: boolean;
  /** a control under the boxes, in the cell */
  under?: Snippet;
}

/** Words across the whole form. */
export interface NoteRow {
  note: string;
  show?: boolean | (() => boolean);
}

export type Row = FieldRow | NoteRow;

/** A section: its semibold heading, then its rows. */
export interface Section {
  title?: string;
  rows: Row[];
}

export function isNote(row: Row): row is NoteRow {
  return "note" in row;
}

export function shows(row: { show?: boolean | (() => boolean) }): boolean {
  return row.show === undefined || (typeof row.show === "function" ? row.show() : row.show);
}
