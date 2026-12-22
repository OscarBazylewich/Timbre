// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.
import type { Screen } from "./Screen.gen";

/**
 * The `nav` event: the main window goes to a screen, on a device (the tray's "Add a profile") or a profile (Edit in
 * Make an EQ). For a window still being made it comes as `nav` in win_args.
 */
export type Nav = { screen: Screen, device: string | null, profile: string | null, };
