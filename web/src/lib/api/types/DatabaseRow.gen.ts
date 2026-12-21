// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.

/**
 * A database's row: its tick, name and address; Type and Rig; its Curves cell ("1,930", "1,204 · from image", "off",
 * "loading…", "failed to load" with the error as its tooltip, or empty); whether it's one you added (its ✕).
 */
export type DatabaseRow = { name: string, url: string, on: boolean, 
/**
 * What it measures: Find's Type words ("IEM", "Headphone", "Earbud"), "" when not known.
 */
type: string, 
/**
 * The rig its measurements use ("5128", "711"), "" when not known.
 */
rig: string, curves: string, error: string | null, extra: boolean, };
