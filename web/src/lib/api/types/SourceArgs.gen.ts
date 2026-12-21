// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.

/**
 * A row of Find… or a file of the app to draw (eq_preview) or put in use (files_use).
 */
export type SourceArgs = { settings?: Record<string, unknown>, 
/**
 * "app", "pc" or "db".
 */
src?: "app" | "pc" | "db", 
/**
 * This PC's row or the database entry.
 */
id?: string, 
/**
 * The app's files (src "app"), of this kind.
 */
names?: string[], name?: string, kind?: "target" | "measurement", 
/**
 * Use: as a target or a measurement ("" or none: as it is).
 */
as?: "target" | "measurement" | "", 
/**
 * Preview: the curve as its file has it (the tracer's target of a graph).
 */
unsmoothed?: boolean, };
