// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.

/**
 * What Sources calls a database you added: its name and group, from squig.link's saved list when it's there, else
 * its address (without "https://") in "Added by you".
 */
export type AddedName = { name: string, group: string, };
