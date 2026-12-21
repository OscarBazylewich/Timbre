// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.
import type { EqFilter } from "./EqFilter.gen";

/**
 * An EQ file's or pasted text's EQ.
 */
export type EqText = { filters: Array<EqFilter>, 
/**
 * its own pre-amp in dB (the Preamp lines added up), None when it has none
 */
preamp: number | null, 
/**
 * what it has that the app's EQs can't, in plain words
 */
left_out: Array<string>, 
/**
 * "Peace", "Room EQ Wizard" or "Equalizer APO"
 */
format: string, };
