// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.

/**
 * The selection of features in use ("features" of settings.json).
 */
export type Features = { 
/**
 * "simple", "advanced" or "custom".
 */
mode: string, 
/**
 * Custom's ticks.
 */
on: Array<string>, 
/**
 * "Hidden features use their default values".
 */
defaults: boolean, 
/**
 * The features in sight now.
 */
shown: Array<string>, };
