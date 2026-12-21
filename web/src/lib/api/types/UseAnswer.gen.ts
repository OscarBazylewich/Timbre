// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.
import type { FilesUsed } from "./FilesUsed.gen";
import type { ListOnlyAnswer } from "./ListOnlyAnswer.gen";

/**
 * A Use, or the entry to trace from its website.
 */
export type UseAnswer = FilesUsed | ListOnlyAnswer;
