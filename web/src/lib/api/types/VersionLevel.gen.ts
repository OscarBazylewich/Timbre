// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.

/**
 * A version's level: the gain it plays at, in dB (its button's tooltip: "Level -3.2 dB").
 */
export type VersionLevel = { key: string, db: number, };
