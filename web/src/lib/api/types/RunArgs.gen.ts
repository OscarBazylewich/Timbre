// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.
import type { Analysis } from "./Analysis.gen";

/**
 * run_start's request: the EQ method ("best_fit"), the settings and the page's analysis.
 */
export type RunArgs = { mode?: "best_fit", settings?: Record<string, unknown>, analysis?: Analysis | null, };
