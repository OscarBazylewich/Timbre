// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.
import type { Look } from "./Look.gen";

/**
 * The line "does the EQ apply?": its words ("✓ <first sentence>" …), its look, and the whole answer (its tooltip,
 * and Check again's bubble).
 */
export type CheckLine = { words: string, look: Look, answer: string, };
