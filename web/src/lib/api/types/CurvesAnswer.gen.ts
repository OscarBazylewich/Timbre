// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.
import type { RigNote } from "./RigNote.gen";

/**
 * The measurement and target as the graph shows them (/api/curves).
 */
export type CurvesAnswer = { seq: number | null, f: Array<number>, meas: Array<number>, target: Array<number>, channels: Array<Array<number>>, channel_names: Array<string>, 
/**
 * The device's name and the target's (the title "<device> → <target>").
 */
name: string, target_name: string, 
/**
 * Error without EQ over the fit range (none when the range can't be used).
 */
no_eq_rms: number | null, band_problem: string | null, rig: RigNote, };
