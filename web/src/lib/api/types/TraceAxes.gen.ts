// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.

/**
 * The picture's axes: Hz by column (x, on a log scale) and dB by row (y), each straight between its anchors; and the
 * marks of the grid lines used between the main lines, at the plot's top and left edges.
 */
export type TraceAxes = { 
/**
 * [column, Hz], by column.
 */
x: [number, number][], 
/**
 * [row, dB], by row.
 */
y: [number, number][], 
/**
 * The plot's top row and left column.
 */
top: number, left: number, 
/**
 * The inner anchors' words: as many as x and y have, less the first and the last.
 */
x_words: Array<string>, y_words: Array<string>, };
