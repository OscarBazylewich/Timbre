// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.

/**
 * Listen's choices ("listen": SW-180).
 */
export type ListenChoices = { 
/**
 * "music", "pink", "white", "sweep" or "tone" (a saved "file" reads back as music).
 */
src: string, 
/**
 * Volume, dB: -60 to 0.
 */
vol: number, 
/**
 * Same level.
 */
lm: boolean, 
/**
 * The Tone slider's place in its range, 0 to 1 (in steps of 1/10,000).
 */
tone: number, 
/**
 * The tone's range, whole Hz from 20 to 20,000.
 */
tone_from: number, tone_to: number, };
