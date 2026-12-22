// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.

export type TraceToolArgs = { tool: "trace" | "draw" | "erase" | "pan", 
/**
 * The tool used, in the picture's pixels: trace, the point clicked; draw, the last point and those after it;
 * erase, two corners of the box. None: the tool is chosen.
 */
points?: [number, number][], 
/**
 * Draw: the pointer went down (one Undo step for the whole drag).
 */
start?: boolean, 
/**
 * Chosen with its key: 2 Trace shows (with a picture).
 */
key?: boolean, have?: number, };
