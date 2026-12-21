// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.

/**
 * The EQ to copy or save: its filters (switched-off ones too) and pre-amp, with Make an EQ's settings.
 */
export type CopyArgs = { settings?: Record<string, unknown>, filters?: Array<{ type: string; freq: number; gain: number; q: number; enabled?: boolean }>, preamp?: number, 
/**
 * The History entry kept with the Copy (none: History's own Copy, which adds nothing).
 */
entry?: Record<string, unknown>, };
