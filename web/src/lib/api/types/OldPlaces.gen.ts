// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.

/**
 * The offer at Make an EQ's first opening: your files' folder, the older copies' folders holding files of yours, and
 * how many files they hold ("offer" false: nothing to move).
 */
export type OldPlaces = { offer: boolean, folder: string, places: Array<string>, count: number, };
