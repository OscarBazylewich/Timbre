// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.

/**
 * Add to APO's choices.
 */
export type SetupArgs = { 
/**
 * "Disable them" (the other lines turned off): ticked unless the page says otherwise.
 */
turn_off?: boolean, 
/**
 * The ticked EQ files (paths from apo_setup_info).
 */
files: Array<string>, 
/**
 * "Disable “Start with Windows” in EQ Switcher".
 */
eq_switcher_autostart_off?: boolean, 
/**
 * "Close EQ Switcher".
 */
eq_switcher_quit?: boolean, };
