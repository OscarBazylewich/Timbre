// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.
import type { Choice } from "./Choice.gen";

/**
 * A filter's list: its choices and which one is shown.
 */
export type Choices = { choices: Array<Choice>, chosen: number, };
