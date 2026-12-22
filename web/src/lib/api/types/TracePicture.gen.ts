// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.

/**
 * trace_picture's answer: the picture's pixels, 4 bytes each (red, green, blue, 255), rows from the top; empty when
 * another picture took its place meanwhile. It goes to the page as bytes, not as JSON.
 */
export type TracePicture = ArrayBuffer;
