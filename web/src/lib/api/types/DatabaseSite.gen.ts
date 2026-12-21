// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.

/**
 * A database as Sources and Find… list it.
 */
export type DatabaseSite = { name: string, url: string, on: boolean, 
/**
 * List only: its entries open on the website.
 */
browse: boolean, group: string, short: string, 
/**
 * "iem", "hp", "earbud" or "".
 */
form: string, 
/**
 * Its folder in the downloads folder.
 */
folder: string, };
