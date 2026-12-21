// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.

export type JsonValue = number | string | boolean | Array<JsonValue> | { [key in string]: JsonValue } | null;
