// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.
import type { ListOnlyAnswer } from "./ListOnlyAnswer.gen";

/**
 * A preview's curve, or the entry to trace from its website.
 */
export type PreviewAnswer = { name: string, kind: "target" | "measurement", 
/**
 * 480 values on the grid (null where a value isn't a number).
 */
vals: Array<number>, } | ListOnlyAnswer;
