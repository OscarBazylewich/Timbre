// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.

/**
 * The playing device's own EQ while it is on: its words on Listen's warning bar, and the line Disable it says.
 */
export type DeviceEq = { 
/**
 * The device's key (Disable it: sw_set_active with no profile).
 */
key: string, device: string, 
/**
 * "<device> has “<profile>” active, which also affects the sound you hear in Listen. Disable it while comparing."
 */
words: string, 
/**
 * "Turned off EQ for <device>. Re-enable it in Devices or the system tray." (the main window's line, 8 s)
 */
off_words: string, };
