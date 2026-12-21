// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.
import type { EqFilter } from "./EqFilter.gen";

/**
 * A version to hear: its key ("off", "sel", an EQ to compare's) and its filters.
 */
export type Version = { key: string, filters: Array<EqFilter>, };
