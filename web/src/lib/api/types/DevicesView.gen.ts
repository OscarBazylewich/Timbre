// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.
import type { DeviceCard } from "./DeviceCard.gen";
import type { DeviceRow } from "./DeviceRow.gen";

export type DevicesView = { rows: Array<DeviceRow>, 
/**
 * The device chosen: the one asked when it is listed, else (at the window's opening) the one playing, else the
 * first row.
 */
chosen: string | null, card: DeviceCard | null, };
