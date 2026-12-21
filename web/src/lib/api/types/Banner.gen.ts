// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.

/**
 * The banner over Devices, Profiles and Settings (never on Make an EQ), and its button.
 */
export type Banner = { words: string, button: string, 
/**
 * "download", "folder" or "setup".
 */
action: string, 
/**
 * Settings shows it too (its card doesn't say it): "isn't loading" shows on Devices and Profiles only.
 */
on_settings: boolean, };
