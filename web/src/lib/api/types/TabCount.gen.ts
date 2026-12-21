// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.
import type { Tab } from "./Tab.gen";

/**
 * A tab with the number of results it shows ("This PC  12…").
 */
export type TabCount = { tab: Tab, 
/**
 * The count as it shows: "1,234", or with "…" while its source still loads.
 */
count: string, words: string, };
