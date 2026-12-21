// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.
import type { AppRow } from "./AppRow.gen";
import type { DatabaseSite } from "./DatabaseSite.gen";
import type { Format } from "./Format.gen";
import type { InputsRigs } from "./InputsRigs.gen";
import type { LayoutRow } from "./LayoutRow.gen";
import type { UnitConv } from "./UnitConv.gen";

/**
 * What the page needs to start (/api/state), and again after file changes, the lists loaded or the tracer's add.
 */
export type EqState = { 
/**
 * Make an EQ's settings, loaded (automatic settings on).
 */
settings: Record<string, unknown>, defaults: Record<string, unknown>, 
/**
 * Every number box's limits ({path: {min, max, unit?, int?, list?}}).
 */
limits: Record<string, unknown>, 
/**
 * The from/to pairs: [from, to, strict].
 */
limit_pairs: Array<[string, string, boolean]>, 
/**
 * Each setting's choices.
 */
choices: Record<string, unknown[]>, 
/**
 * The automatic settings' paths by method.
 */
auto_paths: { [key in string]: Array<string> }, modes: { [key in string]: string }, inputs: InputsRigs, layouts: Array<LayoutRow>, eq_apps: Array<AppRow>, cpu_count: number, 
/**
 * Your Saved EQs folder.
 */
output_dir: string, 
/**
 * The downloads of the online databases.
 */
downloads_dir: string, home: string, 
/**
 * This PC's usual folders (Sources' list when none is chosen).
 */
library_defaults: Array<string>, database_sites: Array<DatabaseSite>, 
/**
 * Sources' groups in their order: [key, words].
 */
database_groups: Array<[string, string]>, 
/**
 * The rigs {key: name}, the rig tags' tooltip notes by database, and the databases' own conversions.
 */
rigs: { [key in string]: string }, rig_notes: { [key in string]: string }, unit_convs: { [key in string]: Array<UnitConv> }, 
/**
 * The file types of Save filters, in their order.
 */
formats: Array<Format>, };
