// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.
import type { Message } from "./Message.gen";
import type { WindowLabel } from "./WindowLabel.gen";

/**
 * The `told` event: a message from another window.
 */
export type Told = { from: WindowLabel, message: Message, };
