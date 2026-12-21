//! AutoEQ Studio's Other measurements of this model (app\eq\compare.py, and service.py's compare routes): every
//! measurement of a model, from the online databases, your folders on this PC and the app, ranked for your target.
//!
//! The biggest factor is the measurement rig: a target is made for one kind of ear simulator (B&K 5128, a 711-type
//! coupler, GRAS 43AG, HMS), and a measurement from another rig differs from it systematically, mostly above ~2 kHz,
//! however good it is. The target can be converted for it (rigs' conversions), so the rig counts by how much error
//! is left after that. Then: agreement with the other measurements on the same rig (an odd one out usually had a fit
//! problem), bass that isn't low compared with them (a poor seal loses bass), how many seatings and channels were
//! averaged, and data quality. The ranking is a recommendation with its reasons, not a guarantee.
//!
//! - `found`: the candidates: database entries whose names have all the query's words (40 at most, yours never cut,
//!   whole-word matches first), entries the app can't download listed with their links, and the model's name made from
//!   a device's.
//! - `rank`: the search (`Compare::search`, `compare`), the downloads 6 at a time (through databases' Downloads, so
//!   through net), the levelling, the agreement and bass within each rig, the ranking, the note over the list.
//! - `score`: a measurement's score and reasons.
//! - `average`: an average of some of the last comparison's measurements, its file and its record.
//!
//! What a search reads comes in a `World`: the lists' downloads, This PC's rows and the rigs.

mod average;
mod found;
mod numpy;
mod rank;
mod score;

pub use average::{AT_LEAST_2, Average, DEFAULT_NAME, SAME_RIG_ONLY, SELECT_TO_AVERAGE};
pub use found::{
    Candidate, IN_THE_APP, LIMIT, Link, Src, THIS_PC, candidates, clean_query, files_rig, matches, tokens,
};
pub use rank::{
    AT_A_TIME, Answer, Ask, Compare, CompareError, ENTER_A_MODEL, Item, LISTS_NOT_READY, Loaded, NO_RIG,
    NOTHING_LOADED, Outcome, Query, SELECTED_BY_YOU, UNKNOWN_RIG, fetch_all, load, site_of,
};
pub use score::{BAD, Facts, GOOD, NEUTRAL, Reason, score};

/// What a search reads: the online lists with their downloads (and the downloads folder, whose copies of database
/// entries aren't your own files), This PC's rows (the app's folders among them), and the rigs.
#[derive(Clone, Copy)]
pub struct World<'a> {
    pub downloads: &'a databases::Downloads,
    pub pc: &'a [library::Group],
    pub rigs: &'a rigs::Rigs,
}
