// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.

/**
 * What the page is told when This PC's search moves (the `library` event): the counts, never the rows.
 */
export type LibraryNews = { scanning: boolean, seen: number, found: number, cloud: number, finished: number | null, error: string, count: number, app_changes: number, changes: number, };
