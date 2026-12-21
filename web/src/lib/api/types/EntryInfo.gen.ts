// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.

/**
 * One entry for the wait for a graph screenshot (db_entry): its names, its database, the link that opens it on the
 * website (list only), and whether that link is only the database's page, where the window says to select the
 * entry.
 */
export type EntryInfo = { id: string, kind: string, name: string, sub: string, tag: string, site: string, site_url: string, link: string | null, site_page: boolean, };
