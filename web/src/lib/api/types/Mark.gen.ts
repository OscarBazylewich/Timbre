// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.

/**
 * What a row shows between its tag and its buttons: the download mark of an online entry that downloads, or "trace
 * from website ↗" for one the app can't download.
 */
export type Mark = { "mark": "download", tip: string, } | { "mark": "trace", words: string, tip: string, };
