// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.

/**
 * A row of the device list.
 */
export type DeviceRow = { key: string, 
/**
 * Your name for it, or Windows'.
 */
name: string, 
/**
 * "Active", "Connected" or "Not connected".
 */
state: string, 
/**
 * "EQ: <profile>", "EQ off", "Compare: EQ off" or "EQ not playing".
 */
eq: string, 
/**
 * The dot: "playing", "connected", "away", or "blocked" (its EQ can't play).
 */
dot: string, 
/**
 * Both lines, and "Windows name: <name>" when you renamed it.
 */
tip: string, };
