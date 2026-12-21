// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.

/**
 * The app's windows, by the label Rust makes each with (plan 1.4); every window loads the same page, which picks its
 * screen by this label (web\src\router.ts).
 */
export type WindowLabel = "main" | "find" | "sources" | "others" | "results" | "history" | "adjust" | "wait" | "help" | "tracer";
