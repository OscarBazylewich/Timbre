// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.

export type UseMenuArgs = { 
/**
 * The page's name for the EQ shown (none: no EQ yet).
 */
shown?: string, 
/**
 * The profile the EQ by hand began from (none: its name says it, or it began from none).
 */
profile?: string, 
/**
 * What that profile's file has that the EQ can't show (its row is off then).
 */
left_out: Array<string>, };
