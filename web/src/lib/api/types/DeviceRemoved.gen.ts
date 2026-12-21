// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.
import type { Removed } from "./Removed.gen";

/**
 * What Remove did: the message with Undo (and what Undo needs), or the bubble at Remove for a connected device.
 * Neither: nothing changed (read-only settings).
 */
export type DeviceRemoved = { words: string | null, undo: Removed | null, refused: string | null, };
