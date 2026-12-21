//! AutoEQ Studio's online databases (app\eq\databases.py): AutoEq's repository on GitHub and the squig.link-style
//! graph sites, the lists of their measurements and targets, and the copies of those lists kept on this PC.
//!
//! - `Lists`: the lists in use. They load on a thread of their own, from the copy kept on this PC while it is
//!   recent (3 days) and made by this reading version, else downloaded, 10 databases at a time; a database whose list
//!   fails keeps its older one, and Sources says why. Each entry has an id that stays the same through every refresh
//!   (sha1 of Python's JSON text, as 1.7.17 made it).
//! - The databases: the app's own (`known_sites`, with their rigs and groups), every other one in squig.link's list,
//!   and the ones you add; which are on in Make an EQ's settings; what each measures (`name_form`, `site_form`).
//! - List-only databases: marked by the app, or after a refusal of their server (kept 7 days); their entries get the
//!   link that opens them on the website.
//! - `Downloads`: an entry's files fetched into downloads\<database>\ when Use, Preview or Other measurements need
//!   them (a whole copy already there used again), and a refusal of the site learned; `Rows`: Find…'s rows of the
//!   entries, made once per list.
//!
//! Every connection goes through `net` (offline, nothing goes out).

mod downloads;
mod downloads_rows;
mod lists;
mod lists_autoeq;
mod lists_cache;
mod lists_directory;
mod lists_only;
mod lists_py;
mod lists_read;
mod lists_sites;

pub use downloads::{
    DownloadError, Downloads, EntryInfo, FILES_AT_A_TIME, ListOnly, NO_DATA, NOT_FOUND, PATH_MAX, browse_note,
    refused_note,
};
pub use downloads_rows::{Row, Rows};
pub use lists::{
    AT_A_TIME, Entry, ListFiles, Lists, ListsNews, ListsStatus, MAX_AGE, RECHECK, Ref, SiteStatus, assign_ids,
};
pub use lists_autoeq::read_autoeq;
pub use lists_cache::{LIST_VERSION, entry_base, load_cache, save_cache};
pub use lists_directory::{DIRECTORY_URL, DirectoryItem, RETRY_AFTER};
pub use lists_only::{RETRY_AFTER_DAYS, entry_link};
pub use lists_py::{ListError, json_loads};
pub use lists_read::{
    MAX_CHANNELS, MAX_SAMPLES, bracketed, clean_targets, graph_config, js_literal_to_json, phone_variants,
    read_graph_site, strip_comments,
};
pub use lists_sites::{
    AddedName, GROUPS, Rig, Site, folder_name, known_sites, name_form, norm_url, site_form, site_on,
};
