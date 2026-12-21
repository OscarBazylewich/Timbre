// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.
import type { Analysis } from "./Analysis.gen";

/**
 * Make an EQ's settings and the page's analysis of the curves (eq_auto, run_start).
 */
export type AutoArgs = { settings?: Record<string, unknown>, analysis?: Analysis | null, };
