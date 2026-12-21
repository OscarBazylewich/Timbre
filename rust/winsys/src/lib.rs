//! AutoEQ Studio's calls to Windows (start.py, ui\winsys.py, switcher\devices.py's reads and check.py's run of the
//! Python app). Part 1 (this unit, R16):
//!
//! - `registry`: the registry behind one wrapper, with an in-memory stand-in for tests; values as 1.7.17's winreg gave
//!   them.
//! - `devices`: the playback endpoints, Equalizer APO's list of them and the device playing now, for the switcher.
//! - `folders`: Documents, Downloads and Equalizer APO's folders for base::places, the stand-in variables first.
//! - `instance`: one running copy per Windows user over 1.7.17's channel and mutex (spike S5).
//! - `hotkey`: the two hotkeys: Qt's key text both ways, Windows' codes, the refusal words, the retry at each poll.
//! - `autostart`: Start with Windows (the Run value), EQ Switcher's Run value, and `--uninstall`'s steps.
//! - `programs`: opening a file, folder or web page; the Configurator; Benchmark; the restart.
//! - `proxy`: Windows' proxy setting, read for net.
//! - `app_id`: the AppUserModelID.
//!
//! Nothing here reaches the copy of AutoEQ Studio you run while the tests' guard is on: the registry isn't written, no
//! program or page is opened, the channel and mutex are test ones, and only test hotkeys (F13 to F24) are registered;
//! each attempt is refused and recorded by base's guard, so its test fails. A build made for working on the app (a
//! debug build) doesn't reach your running 1.7.17 either: no real channel, mutex, Run value or hotkey of yours.

pub mod app_id;
pub mod autostart;
pub mod clipboard;
pub mod devices;
pub mod folders;
pub mod hotkey;
pub mod instance;
pub mod ocr;
pub mod programs;
pub mod proxy;
pub mod registry;
pub mod system;
pub mod tray;
mod win;
