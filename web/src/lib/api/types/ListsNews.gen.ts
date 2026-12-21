// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.

/**
 * What the page is told when the lists change (the `lists` event): only the counts and the change number.
 */
export type ListsNews = { loading: boolean, count: number, changes: number, };
