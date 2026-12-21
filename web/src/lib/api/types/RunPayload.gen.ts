// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.

/**
 * A run's result as Your result shows it (service._run_job's payload): every result's summary, what it was made for
 * (the graph may show another device by then), the pick, the lowest-error one, the pick's case and the settings it
 * ran with (the automatic values put in).
 */
export type RunPayload = { mode: string, results: Array<Record<string, unknown>>, device: string, target_name: string, meas_files: Array<string>, target_file: string, pick: number, best: number, 
/**
 * The fitting's own time, s (one decimal): "Done in N s".
 */
seconds: number, 
/**
 * "target" (it sounds the same as the target), "best" (as close as the limits allow), or none.
 */
pick_case: string | null, ear_db: number | null, settings: Record<string, unknown>, };
