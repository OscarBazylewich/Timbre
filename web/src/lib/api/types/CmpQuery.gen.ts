// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.

/**
 * The model and the target's rig Other measurements opens with (cmp_query).
 */
export type CmpQuery = { query: string, target: string, target_rig: string | null, how: string, 
/**
 * {key: name} of the four rigs.
 */
rigs: { [key in string]: string }, };
