// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.
import type { DeviceChoice } from "./DeviceChoice.gen";
import type { UpdateRow } from "./UpdateRow.gen";

/**
 * Use on device's menu, made as it opens (EQ-USE-01, 02, 04, 05).
 */
export type UseMenu = { 
/**
 * The one row that can't be used, alone: "Calculate first", "Equalizer APO not installed (see Devices)".
 */
note: string | null, 
/**
 * The EQ by hand's own profile: its row first, then a separator.
 */
own: UpdateRow | null, 
/**
 * The device rows (connected ones; all of them when none is connected), then the submenu "Other devices".
 */
devices: Array<DeviceChoice>, other_devices: Array<DeviceChoice>, 
/**
 * "No playback devices" (off), when none.
 */
no_devices: boolean, 
/**
 * Update a profile: the profiles that are on first (the device rows' order), a separator, the others A to Z.
 * Both empty: no submenu (no profiles, or the feature hidden).
 */
update_on: Array<UpdateRow>, update_others: Array<UpdateRow>, };
