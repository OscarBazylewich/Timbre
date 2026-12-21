// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.
import type { Moved } from "./Moved.gen";

/**
 * What Change… did: the counts of the move (the page says "Moved N file(s) to <folder>." and the renamed ones), and
 * whether the app starts again now (false: the same folder, nothing changed).
 */
export type FolderChanged = { moved: Moved, folder: string, restart: boolean, };
