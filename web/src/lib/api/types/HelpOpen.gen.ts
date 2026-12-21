// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.

/**
 * help_open's argument: Help at an entry (none: at the page it shows), asked from the window that asks (F1 there,
 * or a Help button). The setting under the pointer in another window that takes input comes first (GH-F01).
 */
export type HelpOpen = { entry?: string, };
