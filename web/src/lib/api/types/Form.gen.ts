// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.

/**
 * The form a settings box is in: its limits and from/to pairs, and the steps of ↑ ↓ (KEY_STEPS in Settings,
 * ADJUST_STEPS in Adjust the target).
 */
export type Form = "settings" | "adjust" | "editor" | "tone" | "tracer";
