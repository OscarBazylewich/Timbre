// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.

/**
 * What Undo of Remove needs: remove_device's answer.
 */
export type Removed = { key: string, 
/**
 * The device's record as it was, its keys in their order.
 */
rec: Record<string, unknown>, 
/**
 * The keys of the device records when it was removed, in their order.
 */
order: Array<string>, 
/**
 * Windows still listed it: it is hidden until it connects again.
 */
hidden: boolean, };
