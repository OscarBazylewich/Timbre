// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.

/**
 * A row of the layouts' list, for the page (layouts.listing).
 */
export type LayoutRow = { key: string, name: string, group: string, summary: string, fixed: boolean, shelves: boolean, };
