// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.

/**
 * What a request for a window did: made it, found it being made (it shows once its page is ready), or brought it to
 * the front.
 */
export type Opened = "made" | "being made" | "in front";
