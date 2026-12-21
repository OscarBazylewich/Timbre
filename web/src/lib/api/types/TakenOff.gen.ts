// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.
import type { AddToDevice } from "./AddToDevice.gen";

/**
 * A profile taken off a device: the message, and what its Undo sends to sw_add_to_device.
 */
export type TakenOff = { words: string, undo: AddToDevice, };
