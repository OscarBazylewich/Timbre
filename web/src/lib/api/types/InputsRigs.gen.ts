// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.
import type { MeasurementRow } from "./MeasurementRow.gen";

/**
 * The lists of your files with each file's rig tag ({file name: "5128", "711?", ""}).
 */
export type InputsRigs = { rigs: { [key in string]: string }, targets: Array<string>, active_target: string, measurements: Array<MeasurementRow>, device: string, };
