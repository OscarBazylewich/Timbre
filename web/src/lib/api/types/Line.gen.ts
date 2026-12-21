// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.
import type { FileRow } from "./FileRow.gen";
import type { FoundRow } from "./FoundRow.gen";

/**
 * A line of the list, in its order.
 */
export type Line = { "line": "heading", words: string, } | { "line": "row", row: FoundRow, } | { "line": "file", file: FileRow, } | { "line": "note", words: string, };
