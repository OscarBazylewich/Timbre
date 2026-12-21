// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.

/**
 * A device's row: its name (the page cuts a long one in its middle, its tooltip whole) and where it is ("active",
 * "connected", "not connected") in the keys' column.
 */
export type DeviceChoice = { key: string, name: string, place: string, };
