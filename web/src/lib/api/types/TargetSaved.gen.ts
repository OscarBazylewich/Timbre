// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.
import type { InputsRigs } from "./InputsRigs.gen";

/**
 * The adjusted target saved and in use; "before": the settings before (Undo).
 */
export type TargetSaved = { name: string, settings: Record<string, unknown>, before: Record<string, unknown>, inputs: InputsRigs, };
