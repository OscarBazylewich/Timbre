// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.

/**
 * What Add to APO left to say: the problems, together in one warning "Add AutoEQ Studio to APO" (a paragraph each),
 * none when all went well. config.txt not written is an error instead ("Couldn't update config.txt: …"): the dialog
 * stays open.
 */
export type SetupDone = { problems: Array<string>, words: string | null, };
