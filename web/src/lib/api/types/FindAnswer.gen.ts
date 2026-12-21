// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.
import type { Choices } from "./Choices.gen";
import type { Line } from "./Line.gen";
import type { TabCount } from "./TabCount.gen";

/**
 * One drawing of Find….
 */
export type FindAnswer = { lines: Array<Line>, tabs: Array<TabCount>, rig: Choices, form: Choices, site: Choices, sure: boolean, dl: boolean, 
/**
 * Clear filters is on (a filter is).
 */
clear: boolean, 
/**
 * The gray line under the filters ("" hides it).
 */
status: string, };
