// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.

/**
 * The values of the boxes, as text where the user types them.
 */
export type TraceValues = { d1: string, d2: string, f1: string, f2: string, fmin: string, fmax: string, tol: number, ppo: number, dashed: boolean, snap: boolean, every: boolean, name: string, 
/**
 * The boxes' limits in words ("-194 to 194 dB"): of the dB boxes, the Hz boxes, and Save from … to.
 */
allowed_db: string, allowed_hz: string, allowed_save: string, };
