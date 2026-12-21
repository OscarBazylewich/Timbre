// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.
import type { HistAdded } from "./HistAdded.gen";

/**
 * What Copy put on the clipboard: Equalizer APO's text and the pre-amp in it, and the History entry kept.
 */
export type Copied = { apo: string, preamp: number, history: HistAdded | null, };
