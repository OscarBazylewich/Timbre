// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.
import type { CmpReason } from "./CmpReason.gen";
import type { CmpSrc } from "./CmpSrc.gen";

/**
 * One measurement of the answer, ranked.
 */
export type CmpItem = { src: CmpSrc, id: string, name: string, source: string, site: string, rig: string | null, sure: boolean, n_files: number, channels: string, points: number, dev: number | null, bass: number | null, score: number, reasons: Array<CmpReason>, 
/**
 * The sources of the same file elsewhere (counted once).
 */
also: Array<string>, 
/**
 * The other measurements on its rig.
 */
peers: number, variant: string, 
/**
 * Its files' hash: what the average names it by.
 */
hash: string, 
/**
 * Its rig's name, or "unknown rig".
 */
rig_name: string, 
/**
 * Its levelled curve for the chart: every 2nd grid point, to 0.01 dB (`CmpAnswer::f` holds their frequencies).
 */
vals: Array<number>, };
