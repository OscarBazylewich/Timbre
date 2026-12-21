// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.
import type { CmpItem } from "./CmpItem.gen";
import type { CmpLink } from "./CmpLink.gen";

/**
 * The answer of a search (cmp_search).
 */
export type CmpAnswer = { 
/**
 * The model searched for (the fuller name of an entry when the search was done again with it).
 */
query: string, target: string, target_rig: string | null, target_rig_name: string | null, 
/**
 * How the target's rig was known ("from its name", "selected by you" …).
 */
how: string, 
/**
 * Best first.
 */
items: Array<CmpItem>, 
/**
 * "<name> (<source>): <why>" for each one that couldn't be loaded.
 */
errors: Array<string>, 
/**
 * A note over the list, or "".
 */
note: string, 
/**
 * The chart's frequencies: every 2nd grid point, to 0.01 Hz.
 */
f: Array<number>, 
/**
 * Entries the app can't download, with their links.
 */
links: Array<CmpLink>, };
