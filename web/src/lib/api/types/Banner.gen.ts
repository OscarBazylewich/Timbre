// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.

/**
 * The banner over the screens, and its button.
 */
export type Banner = { words: string, button: string, 
/**
 * "download", "folder", "setup" or "configurator".
 */
action: string, 
/**
 * Settings shows it too (its card doesn't say it): "isn't linked" shows on Devices and Profiles only.
 */
on_settings: boolean, };
