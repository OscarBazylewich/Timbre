// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.
import type { Format } from "./Format.gen";

/**
 * Save filters' answer: the files of those names already in Saved EQs (nothing written; the page asks), or each
 * format's file written, the pre-amp in them and the notes of the files.
 */
export type Exported = { exists: Array<string>, } | { written: { [key in Format]?: string }, preamp: number, notes: Array<string>, };
