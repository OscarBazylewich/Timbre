//! AutoEQ Studio's EQ text: what the app reads in EQ files made elsewhere and in its profiles, exactly as the Python
//! app 1.7.17 read it (apoline.py, eq\eqtext.py, switcher\eqfile.py, switcher\level.py):
//!
//! - `apoline`: Equalizer APO's "Filter:" lines as APO reads and plays them (its types, defaults and odd spellings,
//!   a shelf's corner moved to its centre, its biquads and their gain).
//! - `text`: an EQ file's or pasted text's EQ for Make an EQ's "By hand" and Listen's EQs to compare (APO's lines,
//!   Room EQ Wizard's export, Peace presets, plain "frequency gain Q" lines), what it can't hold named.
//! - `eqfile`: what a profile's EQ file holds (filters on, pre-amp, a GraphicEQ), the lines a profile can't have,
//!   and a profile's name from its file's name.
//! - `level`: the one loudness measure (A-weighted pink noise over 241 frequencies), shared by the on/off hotkey's
//!   level matching and Listen's Same level.
//!
//! `py` holds the rules of Python that these depend on (how it reads, rounds and writes numbers, splits lines, and
//! which arithmetic raised an error), so a file reads here as it did there. Reading never fails: a line it can't use
//! is left out and named, or passed over.

pub mod apoline;
pub mod eqfile;
pub mod level;
pub mod py;
pub mod text;

pub use eqfile::{NotAnEqFile, Summary, name_from_file, summary};
pub use level::{Level, LevelCache, Levels, level, listen_levels, loudness};
pub use text::{EqFilter, EqText, FS, FilterLine, filter_line, plain_line, read};
