// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.
import type { Analysis } from "./Analysis.gen";
import type { Note } from "./Note.gen";

/**
 * eq_auto's answer, its keys in /api/auto's order.
 */
export type AutoResult = { 
/**
 * Automatic settings on (auto.enabled).
 */
enabled: boolean, values: Record<string, unknown>, notes: Array<Note>, 
/**
 * The automatic settings among the values that you set yourself: they keep your value.
 */
manual: Array<string>, 
/**
 * The time estimate (s, one decimal) and as Settings to try says it ("~3.3 min").
 */
seconds: number, time: string, 
/**
 * What the run will try: the whole text (the tooltip) and the short line.
 */
search: string, short: string, 
/**
 * The analysis it was made from, as it came.
 */
analysis: Analysis | null, };
