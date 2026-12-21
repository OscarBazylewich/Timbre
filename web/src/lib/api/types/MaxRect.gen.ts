// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.

/**
 * Where the main window's Maximize button is, in the page's CSS pixels from the window's top-left: Rust puts the
 * window over it that Windows asks for Snap layouts (SH-TB-08). A size of 0 takes it away.
 */
export type MaxRect = { x: number, y: number, w: number, h: number, };
