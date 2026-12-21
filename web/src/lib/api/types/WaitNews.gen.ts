// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.

/**
 * What the wait tells the wait window and the window that asked: a picture came (the tracer takes it), or the time
 * limit passed (the asking window's line says so for 60 s).
 */
export type WaitNews = { "got": "picture", from: string, name: string, } | { "got": "timeout", from: string, words: string, };
