// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.

/**
 * The filters of one kind: Rig ("" any, "fits" the same rig as your target or changed for it, a rig's key, "-" not
 * known, "mixed"), Type ("" any, "iem", "hp", "earbud", "-" not known), Source ("" any, a database's short name), and
 * the ticks Known rig and Available to download.
 */
export type Filters = { rig: string, form: string, site: string, sure: boolean, dl: boolean, };
