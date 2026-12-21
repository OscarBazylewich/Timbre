// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.
import type { Filters } from "./Filters.gen";

/**
 * Find…'s filters, one set per window ("picker": SW-181).
 */
export type PickerFilters = { target: Filters, measurement: Filters, };
