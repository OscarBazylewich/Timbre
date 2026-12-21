//! The automatic read of a picture of a graph from a CrinGraph website (ui\trace_auto.py), with no help from the
//! user:
//! - the grid of the graph in the picture (`plot`), the labels read with the text reader and matched to the grid
//!   (`labels`, with the parts given to the reader in `strip`), the numbers drawn for labels too small for the reader
//!   (`digits`), and the six checks of the axes with their words (`labels::axes`);
//! - the measurement's curve, its left and right channels followed as a band (`band` and its parts), with its checks
//!   (`band_checks`);
//! - the gray target line, beside the measurement or alone (`target`);
//! - the whole read, its further tries with looser limits, and the words the window shows after it (`read`).
//!
//! `ndimage` and `band_np` hold the parts of SciPy and NumPy these use.
//!
//! The limits each come from trace_auto.py, where its comment says how it was measured. `Rules` holds those a check
//! turns off to show what its rule does (the Python tests replace them); the app reads with `Rules::default()`.

pub mod band;
pub mod band_checks;
pub mod band_colour;
pub mod band_cuts;
pub mod band_lines;
pub mod band_np;
pub mod band_parts;
pub mod digits;
pub mod labels;
pub mod ndimage;
pub mod plot;
pub mod read;
pub mod strip;
pub mod target;

use std::sync::{Arc, LazyLock};

pub use digits::{Digits, Drawer, DrawnNumbers};
pub use labels::{Axes, Cand, Check, DbAt, DbFit, HzLabel, HzVotes, Want, axes, read_db, read_hz};
pub use plot::{Fit, Found, Grid, Peak, Steps, Why, find_plot};
pub use read::{AutoRead, Read, Way, auto_read, read_with};
pub use strip::{Reading, Strip, StripWord, Strips, Treatment, read_strip};

/// The frequency ticks of a CrinGraph graph (its graphtool.js: 2, 3, 4, 5, 6, 8, 10, 15 in each decade, and 20 kHz).
pub const TICKS: [f64; 25] = [
    20.0, 30.0, 40.0, 50.0, 60.0, 80.0, 100.0, 150.0, 200.0, 300.0, 400.0, 500.0, 600.0, 800.0, 1000.0, 1500.0, 2000.0,
    3000.0, 4000.0, 5000.0, 6000.0, 8000.0, 10000.0, 15000.0, 20000.0,
];

/// log10(tick / 20): 0 to 3.
pub static LOGT: LazyLock<[f64; 25]> = LazyLock::new(|| TICKS.map(|t| (t / 20.0).log10()));

/// The ends of a grid from 20 Hz to 20 kHz (places in TICKS).
pub const ALL_ENDS: &[(usize, usize)] = &[(0, 24)];
/// A grid from 20 or 30 Hz to 15 or 20 kHz (two of six websites draw no line at 20 Hz and at 20 kHz).
pub const FAINT_ENDS: &[(usize, usize)] = &[(0, 24), (1, 24), (0, 23), (1, 23)];
/// The ways a part of the picture is given to the text reader, in turn: enlarged so many times, in that treatment.
pub const TREATMENTS: [(f64, Treatment); 6] = [
    (4.0, Treatment::Plain),
    (6.0, Treatment::Gray),
    (8.0, Treatment::Plain),
    (3.0, Treatment::Gray),
    (5.0, Treatment::Plain),
    (8.0, Treatment::Gray),
];
/// The same for each dB label by itself, when the strip of all dB labels did not give sufficient labels: 3 copies of
/// the label side by side (measured on the real pictures: the most labels read, and no label read wrongly).
pub const LABEL_TREATMENTS: [(f64, Treatment); 4] =
    [(10.0, Treatment::Gray), (8.0, Treatment::Gray), (7.0, Treatment::Gray), (4.0, Treatment::Plain)];
/// read_db's last reads, with the edges made stronger.
pub const SHARP_TREATMENTS: [(f64, Treatment); 3] =
    [(4.0, Treatment::Sharp), (6.0, Treatment::Sharp), (8.0, Treatment::Sharp)];
pub const LABEL_COPIES: usize = 3;
/// Labels that agree, for each axis (and at most one against for each 3 that agree).
pub const MIN_LABELS: usize = 3;
/// dB between grid lines (the first one wins when two fit equally).
pub const DB_STEPS: [f64; 5] = [-5.0, -10.0, -2.5, -2.0, -1.0];
/// A usual dB axis of a graph of an IEM or headphone (SPL): its smallest span, and the lowest and highest values on
/// it (CrinGraph's graphs show about 40 to 80 dB; a scale of 10 dB to 130 dB holds all usual levels).
pub const DB_MIN_SPAN: f64 = 15.0;
pub const DB_LOWEST: f64 = 10.0;
pub const DB_HIGHEST: f64 = 130.0;
/// The lowest value of the dB axis of a graph with only a target line: a CrinGraph website shows a target around
/// 0 dB (a real picture: -20 dB to 20 dB).
pub const DB_TARGET_LOWEST: f64 = -40.0;
/// drawn_labels: the lowest score of the best dB axis and its lowest lead over the next one (measured on 49 real
/// pages as JPEG 60 and at 75 % size, again with fontdue's numbers: spikes\S9-digits\DECISION.md).
pub const DRAWN: (f64, f64) = (0.5, 0.03);

/// The limits a check turns off or changes to show what its rule does (the app reads with the default).
#[derive(Clone)]
pub struct Rules {
    /// The ends a grid with faint lines may have (FAINT_ENDS).
    pub faint_ends: &'static [(usize, usize)],
    /// The fewest lines of a grid that has a line at some of the ticks only.
    pub few_ticks: usize,
    /// Levels between the picture's most common colour and the colour inside the grid (a second pass past it).
    pub own_bg: f64,
    /// How many other common colours are tried as the background when no grid is found.
    pub other_bgs: usize,
    /// read_hz's second read starts this share of the grid's width higher.
    pub labels_up: f64,
    /// A grid narrower than 600 px has its labels enlarged more, down to this width (a real page at 75 % size, 540
    /// px: "100" was read as "tee").
    pub small_grid: f64,
    /// read_db's last reads with the edges made stronger.
    pub sharp: bool,
    /// votes: frequency labels read without their "k" count with the vote three powers higher when it has this many
    /// ticks (0: not used).
    pub k_lost: usize,
    /// db_fit: rows against with one and the same value count once.
    pub same_once: bool,
    /// narrow_err: a fit's error from each line's three columns.
    pub narrow: bool,
    /// plot_with: the rows of the first pass kept with the lines of the second.
    pub rows_kept: bool,
    /// uniform_rows: how many times it looks again without the weakest peak.
    pub weak_rows: usize,
    /// heavy_fit: the fewest lines it fits by their heights (0: not used).
    pub heavy_lines: usize,
    /// drawn_labels' limits (None: not used; the Python tests turn it off for their look-alikes, whose sharp labels
    /// it would read in place of the stand-in for the reader).
    pub drawn: Option<(f64, f64)>,
    /// drawn_labels: all labels of an axis in one font and size.
    pub drawn_one_look: bool,
    /// A test's stand-ins for steps (none in the app).
    pub steps: Option<Arc<dyn Steps>>,
}

impl Default for Rules {
    fn default() -> Rules {
        Rules {
            faint_ends: FAINT_ENDS,
            few_ticks: 10,
            own_bg: 2.0,
            other_bgs: 2,
            labels_up: 0.02,
            small_grid: 400.0,
            sharp: true,
            k_lost: 2,
            same_once: true,
            narrow: true,
            rows_kept: true,
            weak_rows: 2,
            heavy_lines: 6,
            drawn: Some(DRAWN),
            drawn_one_look: true,
            steps: None,
        }
    }
}

impl std::fmt::Debug for Rules {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Rules {{ drawn: {:?}, .. }}", self.drawn)
    }
}
