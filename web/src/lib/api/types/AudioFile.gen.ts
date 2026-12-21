// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.

/**
 * Your audio file read: the row's line ("<name> (N s, loops)", or "Couldn't read <name>. Use an MP3, FLAC, WAV, or
 * OGG file."), whether it can play, and its seconds.
 */
export type AudioFile = { name: string, words: string, read: boolean, seconds: number | null, };
