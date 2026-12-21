// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.

/**
 * features_set's argument: a selection chosen (mode, with Custom's ticks or the ones it had), the tick "Hidden
 * features use their default values", or Your EQ app chosen.
 */
export type FeaturesArgs = { 
/**
 * "simple", "advanced" or "custom" (none: the selection stays).
 */
mode?: string, 
/**
 * Custom's ticks (none: the ones it had; a first Custom starts from what was in sight).
 */
on?: Array<string>, defaults?: boolean, 
/**
 * Your EQ app was chosen: the layout, sliders and file types put aside are forgotten (the new app's stay).
 */
app_chosen?: boolean, 
/**
 * Make an EQ's settings shown now (none: the saved ones).
 */
settings?: Record<string, unknown>, };
