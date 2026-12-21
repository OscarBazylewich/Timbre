// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.

/**
 * The EQ shown as the page sends it for Use on device: its filters (as edited) and pre-amp, the File name, Make an
 * EQ's settings, and the page's name for it.
 */
export type UseArgs = { 
/**
 * The device's key.
 */
device: string, filters: Array<{ type: string; freq: number; gain: number; q: number; enabled?: boolean }>, 
/**
 * The pre-amp shown (none: minus the highest boost).
 */
preamp?: number, 
/**
 * The File name (or the automatic name): the new profile's name.
 */
name: string, settings?: Record<string, unknown>, 
/**
 * The page's name for the EQ shown (its edits then follow into the profile).
 */
shown?: string, };
