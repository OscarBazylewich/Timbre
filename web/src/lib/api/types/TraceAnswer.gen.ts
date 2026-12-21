// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.
import type { TraceBox } from "./TraceBox.gen";
import type { TraceFiles } from "./TraceFiles.gen";
import type { TraceState } from "./TraceState.gen";

/**
 * The window after a step, and what the step says. What isn't there says nothing.
 */
export type TraceAnswer = { state: TraceState, 
/**
 * Message boxes (title, words), one after the other.
 */
boxes: Array<TraceBox>, 
/**
 * A bubble at the button clicked: what to do first, or the gaps a save drew straight.
 */
bubble: string | null, 
/**
 * A question to ask, then the command again with its answer.
 */
ask: TraceBox | null, 
/**
 * trace_set: why a value box's text isn't used (its tooltip while it is bad).
 */
bad: string | null, 
/**
 * trace_add: a file was added (the page tells the main window: InputsChanged).
 */
added: boolean, 
/**
 * trace_save_txt with no place yet: the files' names, and the folder the dialog starts in.
 */
files: TraceFiles | null, };
