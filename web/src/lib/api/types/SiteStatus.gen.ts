// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.

/**
 * A database's line in Sources: its entry count, when its list was made, whether it is list only, and why its list
 * failed to load (the error's words; None when it didn't). A failure of the whole refresh is one line "all", with
 * no address.
 */
export type SiteStatus = { name: string, url: string, count: number, error: string | null, group: string, extra: boolean, 
/**
 * When its list was made (seconds since 1970).
 */
updated: number | null, list_only: boolean, };
