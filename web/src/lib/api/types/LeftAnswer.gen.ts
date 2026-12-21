// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.

/**
 * What a box does as you leave it (web\src\lib\forms\types.ts's LeftAnswer): a value to use (null: none), what the
 * box shows now (null: as it is), words to say ("Adjusted to …").
 */
export type LeftAnswer = { value: unknown, show: string | null, say: string | null, };
