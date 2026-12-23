// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.
import type { SetupFile } from "./SetupFile.gen";

/**
 * What the dialog "Add Timbre to Equalizer APO" shows (SH-SU-01 to 05), read as it opens.
 */
export type SetupInfo = { 
/**
 * config.txt's lines that are on and aren't Timbre's (the part "Lines in config.txt", with "Disable
 * them" ticked).
 */
others: Array<string>, 
/**
 * The part "EQ Switcher": its note (with its line in config.txt), and its two tick boxes when they apply.
 */
eq_switcher_note: string | null, eq_switcher_autostart: boolean, eq_switcher_running: boolean, 
/**
 * The EQ files config.txt includes (on or off) in APO's folder that aren't profiles yet: each ticked.
 */
files: Array<SetupFile>, 
/**
 * "The enabled EQ file becomes the active EQ for <device>" (the playing device has no profiles). Also with no
 * files: the enabled one is a profile already (a try before this one made it).
 */
playing_note: string | null, 
/**
 * The name of the backup of config.txt that Set up makes.
 */
backup: string, };
