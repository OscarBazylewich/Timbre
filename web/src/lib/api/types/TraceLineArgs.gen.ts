// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.

export type TraceLineArgs = { line: "y1" | "y2" | "x1" | "x2", 
/**
 * A drag: the row or the column it is at.
 */
at?: number, 
/**
 * The drag's end.
 */
end?: boolean, 
/**
 * An arrow key in place of a drag.
 */
arrow?: "up" | "down" | "left" | "right", shift?: boolean, 
/**
 * The zoom: screen pixels a picture pixel.
 */
zoom: number, have?: number, };
