// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.
import type { Version } from "./Version.gen";

export type AudioArgs = { 
/**
 * The sound: music, pink, white, sweep, tone, or file (your audio file, read first with audio_open_file).
 */
source?: "music" | "pink" | "white" | "sweep" | "tone" | "file", 
/**
 * The versions to hear, in order: "off", "sel", then each EQ to compare's key, each with its filters.
 */
versions?: Array<Version>, 
/**
 * The version heard, by its key.
 */
chosen?: string, 
/**
 * The volume in dB, -60 to 0.
 */
volume?: number, 
/**
 * Same level.
 */
same_level?: boolean, 
/**
 * The tone's frequency in Hz; one the sound card can't play is moved to the nearest it plays (`tone_hz` and
 * `tone_top` of the answer).
 */
tone_hz?: number, };
