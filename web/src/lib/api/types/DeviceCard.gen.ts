// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.
import type { CardProfile } from "./CardProfile.gen";
import type { ProfileChoice } from "./ProfileChoice.gen";

/**
 * The chosen device's card.
 */
export type DeviceCard = { key: string, name: string, 
/**
 * "<Active|Connected|Not connected>" + " (not in Windows device list)" + " · Windows name: <name>".
 */
state: string, 
/**
 * Windows' name (the Rename dialog's placeholder) and yours (its box).
 */
label: string, nickname: string | null, 
/**
 * A device Windows lists without Equalizer APO: the warning bar's words.
 */
no_apo: string | null, 
/**
 * APO's Configurator is there (the warning bar's "Open APO's Configurator").
 */
configurator: boolean, 
/**
 * Off is chosen.
 */
off: boolean, 
/**
 * Under Off (Match loudness when EQ is off): how "off" plays.
 */
off_note: string | null, profiles: Array<CardProfile>, 
/**
 * The profiles not on this device, A to Z (numbers as numbers).
 */
add: Array<ProfileChoice>, 
/**
 * Its EQ is off for now, to compare (no check then: APO plays the flat file).
 */
comparing: boolean, 
/**
 * The line "does the EQ apply?" shows (APO found, the device in Windows' list, not off to compare): ask sw_check.
 */
check: boolean, 
/**
 * The card's last line, gray: how to switch profiles.
 */
last_line: string, };
