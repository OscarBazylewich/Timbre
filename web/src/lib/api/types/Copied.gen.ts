// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.
import type { HistAdded } from "./HistAdded.gen";

/**
 * What Copy put on the clipboard: Equalizer APO's text and the pre-amp in it, and the History entry kept.
 */
export type Copied = { apo: string, preamp: number, history: HistAdded | null, 
/**
 * History's words when it couldn't keep the entry: the text is copied all the same, and the page says
 * "Couldn't add EQ to History: <words>" for 8 s (EQ-HIST-07).
 */
history_error: string | null, };
