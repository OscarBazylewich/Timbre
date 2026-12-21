// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.

/**
 * An entry the app can't download, listed with the link that opens it on the website (to trace a picture of it).
 */
export type CmpLink = { id: string, name: string, site: string, 
/**
 * Its rig's name ("B&K 5128"), when known.
 */
rig: string | null, link: string | null, };
