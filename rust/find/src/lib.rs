//! AutoEQ Studio's Find… (ui\picker.py's search and drawing, without its widgets): one search over three sources,
//! In the app (your targets, or your measurements as devices with their files), This PC (library's rows) and Online
//! databases (about 55,000 entries, made into rows once per list).
//!
//! - The words: every word typed must be in a row's text; the online rows A to Z, the model typed itself first, then
//!   the names that start with the first word.
//! - The tabs All, In the app, This PC and Online databases, each with the number of results it shows ("…" while its
//!   source still loads).
//! - The filters Rig (with "Same rig as your target" for a measurement), Type and Source (databases only), and the
//!   ticks Known rig and Available to download; each choice says how many results it would leave. They are kept for
//!   the next Find…, apart for targets and measurements (`Filters::saved`, `Filters::keep`).
//! - The list: a heading per source in All, at most 40 This PC rows and 120 online rows there (400 on a tab of its
//!   own), then "N more"; "No results", "No items" or, on This PC's tab, "No new files on this PC"; "N more
//!   hidden by filters". Each row with its rig tag and tooltip, its marks and its buttons' words. Only the rows shown
//!   go to the page.

mod answer;
mod ask;
mod rows;

pub use answer::{
    Button, Choice, Choices, DOWNLOAD_TIP, FILE_TIP, FileRow, FindAnswer, FoundRow, LIMIT_ALL_DB, LIMIT_ALL_PC,
    LIMIT_ONE, LOADING, Line, Mark, OFFLINE, PREVIEW_TIP, TRACE_TIP, TRACE_WORDS, TabCount, Tag, commas,
};
pub use ask::{Filters, FindAsk, Tab};
pub use rows::{Find, RigWords, SiteRef, Src, View, entry_rig};
