// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.
import type { Filters } from "./Filters.gen";
import type { Tab } from "./Tab.gen";

/**
 * One drawing of Find… (picker.py's state): the kind, the tab, the words typed, the filters and the ticks, what the
 * window shows of its own, and Make an EQ's settings.
 */
export type FindRowsArgs = { settings?: Record<string, unknown>, kind?: "target" | "measurement", tab?: Tab, 
/**
 * What the search box holds.
 */
words?: string, filters?: Filters, 
/**
 * Targets and measurements: the other kind listed too.
 */
any_kind?: boolean, 
/**
 * The measurements in the app whose files show (Show files), by name.
 */
expanded?: string[], 
/**
 * The rows whose curve is on the graph (Preview), by key.
 */
previews?: string[], 
/**
 * The row whose Use is downloading, by key.
 */
busy?: string | null, };
