//! AutoEQ Studio's switcher: each playback device's own EQ through Equalizer APO, and the app's settings file, kept
//! exactly as 1.7.17 kept them (app\switcher\core.py, apo.py and devices.py), so 1.7.17 and this app read each
//! other's files byte for byte:
//!
//! - `settings`: settings.json read and checked (every key kept, in its order; damaged and locked files).
//! - `state`: the Switcher: the devices and the profiles each one has, the one switched on, Next EQ, the loudness
//!   matching of "off" and of a device's profiles, and switcher.txt kept in step.
//! - `profiles`: EQ files made profiles (names, file names, the 2 MB limit) and what the screens ask of them.
//! - `devices`: Windows' playback endpoints grouped as the devices you'd name (winsys reads them).
//! - `apo`: Equalizer APO's folder: switcher.txt, config.txt's Add and Remove, the files config.txt includes.
//! - `py`: the rules of Python these depend on (str() of a value, an OSError's words, Windows' path joins).
//!
//! The actions built on these (EQ off for now, remove and restore a device, update and restore a profile, rename
//! and delete, EQ Switcher's bring-over, the APO check's words) have files of their own.

pub mod apo;
pub mod bring_over;
pub mod check;
pub mod compare;
pub mod devices;
pub mod profile_update;
pub mod profiles;
pub mod py;
pub mod remove;
pub mod rename;
pub mod settings;
pub mod state;

pub use apo::{Apo, Section, device_id_ok, plain_profile_file, switcher_text};
pub use devices::{Device, DeviceReader, Endpoint, RenderKey, StandIn, endpoints_from, group, playing_id};
pub use profiles::{EQ_FILE_LIMIT, Error, Profile, file_name, read_eq};
pub use state::{COMPARE_FILE, Compare, DeviceRecord, Listener, OffLevel, Switcher, Told, What, shown, sort_key};
