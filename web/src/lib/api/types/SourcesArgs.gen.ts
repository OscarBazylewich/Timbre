// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.
import type { SourcesChange } from "./SourcesChange.gen";

export type SourcesArgs = { settings?: Record<string, unknown>, 
/**
 * The search box's words ("Search databases…").
 */
search?: string, 
/**
 * Which databases show: all, those on, those off.
 */
show?: "all" | "on" | "off", change?: SourcesChange, };
