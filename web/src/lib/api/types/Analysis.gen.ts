// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.
import type { BandWhy } from "./BandWhy.gen";

/**
 * What the EQ has to do, as the automatic settings see it (autoset.analyse's dict, its keys in its order).
 */
export type Analysis = { 
/**
 * Measurement files (seatings, channels).
 */
n_files: number, 
/**
 * The highest frequency every file has data at (Hz).
 */
data_top: number, 
/**
 * Where the files start to differ by over 2 dB, from 5 kHz (Hz; none with one file, or when they agree).
 */
unstable_from: number | null, 
/**
 * The highest of Fit up to's choices the files agree to within 1.5 dB from 5 kHz (Hz).
 */
agree_to: number | null, 
/**
 * The automatic Fit up to (Hz), and why.
 */
band_top: number, band_why: BandWhy, 
/**
 * The top of the range actually scored: yours when you set Fit up to (or automatic settings are off). An
 * analysis made by hand may leave it out: band_top then.
 */
score_top?: number, 
/**
 * The largest boost and cut the correction needs (dB, smoothed over 1/12 octave), and where (Hz).
 */
need_boost: number, boost_at: number, need_cut: number, cut_at: number, 
/**
 * Peaks and dips of the correction at least 1 dB high.
 */
features: number, 
/**
 * The Q of the narrowest peak or dip 2 dB high or more (1 when none), and where (Hz).
 */
q_need: number, q_at: number | null, 
/**
 * The bass (20 to 100 Hz) against the midrange (300 Hz to 1 kHz), and the top 40 % of the range against 1 to
 * 3 kHz when the range reaches 12 kHz (dB, the target minus the measurement).
 */
bass_step: number, treble_step: number, 
/**
 * The RMS error with no EQ over the scored range (dB).
 */
no_eq_rms: number, 
/**
 * The curves and settings it was made from (analysis_key), when the app made it.
 */
key?: string, };
