// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.
import type { VersionLevel } from "./VersionLevel.gen";

/**
 * The levels of each version, as their buttons' tooltips say them ("Level -3.2 dB"), and the tone within what the
 * sound card plays, for the tone row.
 */
export type Levels = { levels: Array<VersionLevel>, 
/**
 * The tone's frequency as it plays, in Hz (1000 until one is set).
 */
tone_hz: number, 
/**
 * The highest tone the card plays, in Hz: half its rate less 1, at most 20000. From and To are used up to it (the
 * slider moves between them). As for a card of 48 kHz until the first Play or file, which asks the card its rate;
 * the same from then on.
 */
tone_top: number, };
