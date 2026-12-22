// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.
import type { TraceChoice } from "./TraceChoice.gen";

/**
 * 3 Save's list, buttons and notes.
 */
export type TraceSave = { 
/**
 * "The graph shows": the choices and the one chosen.
 */
choices: Array<TraceChoice>, shows: string, 
/**
 * "Target of the graph" shows; its targets, and the one chosen (its file; null: none).
 */
from_target: boolean, targets: Array<TraceChoice>, comp: string | null, 
/**
 * The gray words in "Target of the graph" with none chosen.
 */
no_target: string, 
/**
 * The add button's name, and the gray line that says what it does.
 */
add: string, what: string, note: string, 
/**
 * "Add the target line as target…" shows; the name it suggests.
 */
target_line: string | null, };
