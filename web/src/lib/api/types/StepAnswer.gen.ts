// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.

/**
 * What a number box does at ↑ ↓ (types.ts's StepAnswer).
 */
export type StepAnswer = { "do": "nothing" } | { "do": "show_in_use", text: string, } | { "do": "use", text: string, value: unknown, };
