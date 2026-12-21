// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.
import type { RigState } from "./RigState.gen";

/**
 * The rig state the curves carry, its arrays on the curves' grid (0.01 dB), and the rigs' names.
 */
export type RigNote = { names: { [key in string]: string }, state: RigState, 
/**
 * Whether the target is converted: Rig change on and a conversion available.
 */
applied: boolean, 
/**
 * Rig change's tick.
 */
enabled: boolean, meas_rig: string | null, meas_sure: boolean, target_rig: string | null, 
/**
 * How the target's rig was known ("from its name", "from <database>", "unknown").
 */
target_how: string, 
/**
 * "iem" or "headphone": the kind of device the conversion is for.
 */
device: string | null, 
/**
 * The database whose own conversion is used.
 */
unit: string | null, 
/**
 * Converted by the measurement's own curve.
 */
by_curve: boolean | null, 
/**
 * The models the conversion was made from, and its error figures by band.
 */
models: number | null, bands: { [key in string]: Array<number> } | null, 
/**
 * What is added to the target, how far off that may be, and how far a model's own difference was from it.
 */
conversion: Array<number> | null, uncertainty: Array<number> | null, mismatch: Array<number> | null, 
/**
 * The rig the rigs' average goes through, for a pair with too few models of its own.
 */
via: string | null, 
/**
 * Why the rigs couldn't be worked out (rig_status only: a fault, which never stops the curves loading).
 */
error: string | null, };
