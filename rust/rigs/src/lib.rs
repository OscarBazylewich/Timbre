//! Which measurement rig (ear simulator) a curve comes from or a target is made for, and converting a target to the
//! measurement's rig. It replaces app\eq\rigs.py, rigmap.py and rigconv.py (and pipeline.rig_status):
//!
//! - `tags` (rigs.py): the four rigs; a database entry's rig, a file's (from where it came from, its database's
//!   download folder or "(tag)", a rig named in its name) and a target's (its record, its name, a database target of
//!   its name), with how sure each is; the tags the page shows ("5128", "711?" for a guess, "" when unknown).
//! - `rigmap` (rigmap.py): which rig each database measures on, worked out from its measurements, and the words of
//!   the rig tags' tooltips.
//! - `rigconv` (rigconv.py): the conversions between rigs (the rigs' average, a database's own, by the measurement's
//!   own curve), how close a measurement can get to a target's rig (for ranking), the search list's marks, and the
//!   target's text converted.
//! - `status` (rigconv.status): the rig state the curves carry, which never stops the curves loading.
//!
//! data\rigdata.json and data\rigmap.json are app\eq's files byte for byte, built into the program (nothing reads
//! app\ after the switch-over); each is read once (RigData::shipped, RigMap::shipped). What rigs needs of the online
//! databases (a database by its address, the list of databases, their entries, the downloads folder) comes through
//! the `Databases` trait, and the record of where your files came from through `Records` (store's Sources).

mod py;
pub mod rigconv;
pub mod rigmap;
pub mod status;
pub mod tags;

pub use rigconv::{Bands, Conversion, Expected, How, Pair, RigData, Side, Unit, UnitConv, error_of};
pub use rigmap::{RigMap, norm_url, unit_key};
pub use status::{RigState, RigStatus, convert_enabled};
pub use tags::{
    ADJUSTED, Databases, EntryRef, FROM_ITS_NAME, FoundGroup, Item, OLD_ADJUSTED, RIGS, Records, Rig, Rigs, Site,
    TargetRig, UNKNOWN, autoeq_source, is_rig, rig_name, rig_names,
};
