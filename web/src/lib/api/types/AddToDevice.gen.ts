// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.

/**
 * A profile added to a device (Add a profile, Import for a device, and the Undo of a profile taken off it: then it
 * goes back in its place, on only if it was, its last-EQ mark too).
 */
export type AddToDevice = { key: string, id: string, 
/**
 * Switched on (Add a profile: true; Undo: as it was; a device's only profile is switched on anyway).
 */
switch_on?: boolean, 
/**
 * Undo: its place in the device's list.
 */
at?: number, 
/**
 * Undo: it was the device's last EQ (the on/off hotkey's way back).
 */
last?: boolean, 
/**
 * Undo: the profile's name, for "Can't undo: … was deleted from Profiles".
 */
name?: string, };
