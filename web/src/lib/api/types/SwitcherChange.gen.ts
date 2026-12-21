// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.
import type { What } from "./What.gen";

/**
 * The `switcher` event: what changed (devices, profiles, active, settings, apo), and the switcher's info of it.
 */
export type SwitcherChange = { what: What, 
/**
 * Devices: another device plays now.
 */
playing_changed: boolean | null, 
/**
 * Active: the device whose EQ changed.
 */
key: string | null, 
/**
 * Apo: why switcher.txt couldn't be written.
 */
error: string | null, };
