// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.
import type { Format } from "./Format.gen";

export type ExportArgs = { settings?: Record<string, unknown>, filters?: Array<{ type: string; freq: number; gain: number; q: number; enabled?: boolean }>, preamp?: number, 
/**
 * The File name.
 */
name?: string, 
/**
 * The file types (none: those ticked in Settings › Saved files).
 */
formats?: Array<Format>, 
/**
 * Write over files of those names in Saved EQs (asked first).
 */
replace?: boolean, };
