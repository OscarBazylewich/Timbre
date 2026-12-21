// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.

/**
 * An EQ file's or pasted text's EQ to read (Manual's Import an EQ file… and Paste filters, Listen's): the text, or
 * a file of this PC by its path (20 MB at most); the settings give the sample rate.
 */
export type ReadArgs = { text?: string, path?: string, settings?: Record<string, unknown>, };
