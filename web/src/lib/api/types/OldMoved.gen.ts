// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.

/**
 * What the move did (the page writes the words, lib\forms\your-files.ts): the files moved, those kept beside a
 * different file of their name, the highest copy number given, and the folder they went to.
 */
export type OldMoved = { folder: string, moved: number, renamed: number, highest: number, };
