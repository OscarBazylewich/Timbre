// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.

export type TraceSetArgs = { 
/**
 * What to set. "default": back to the app's value (`value`: the setting, or "all" for Revert to defaults).
 */
what: "d1" | "d2" | "f1" | "f2" | "fmin" | "fmax" | "tol" | "ppo" | "dashed" | "snap" | "every" | "name" | "shows" | "comp" | "tab" | "default", 
/**
 * The value boxes and the name: their text; tol, ppo and tab: a number; the tick boxes: a boolean; shows: a key
 * of the state's choices; comp: a target's file.
 */
value: string | number | boolean, 
/**
 * The value box is left (not typed in): a value past its limits goes to the limit.
 */
left?: boolean, have?: number, };
