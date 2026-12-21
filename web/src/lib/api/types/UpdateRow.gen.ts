// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.

/**
 * A row that puts the EQ shown into a profile.
 */
export type UpdateRow = { id: string, name: string, 
/**
 * The row's words: "Update “<name>”" (the EQ by hand's own row) or the name (Update a profile's rows).
 */
text: string, 
/**
 * Where it is on, in the keys' column ("off", "active on A and 2 more devices"), and those devices' names.
 */
place: string, on_names: Array<string>, enabled: boolean, 
/**
 * Its tooltip, and the tooltip when the page cut the name (it names the profile then).
 */
tip: string, tip_cut: string, };
