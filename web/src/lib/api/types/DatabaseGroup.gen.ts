// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.
import type { DatabaseRow } from "./DatabaseRow.gen";

/**
 * A group's heading row: its title, "N of M on · <curves>", its tick (all on, none, or some: "mixed").
 */
export type DatabaseGroup = { key: string, title: string, line: string, tick: "on" | "off" | "mixed", rows: Array<DatabaseRow>, };
