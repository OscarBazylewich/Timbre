//! The running mutex: "AutoEQStudioRunning" while the app runs (not in a test copy; "AutoEQStudioRunning-test" in the
//! test build). Nothing waits on it: Setup and the uninstaller (Inno Setup's CheckForMutexes) only ask whether it is
//! there, to offer closing the app before files are replaced.

use std::io;

use windows::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError, SetLastError, WIN32_ERROR};
use windows::Win32::System::Threading::{CreateMutexW, OpenMutexW, SYNCHRONIZATION_SYNCHRONIZE};
use windows::core::PCWSTR;

use super::names::MutexName;
use crate::win::{Handle, wide};

/// The mutex, held until dropped (the app keeps it for its whole run, as start.py keeps `_RUNNING`).
pub struct Held {
    _handle: Handle,
    /// Another program held it already (1.7.17 doesn't ask; R16 may log it).
    pub existed: bool,
}

/// The mutex made as start.py makes it: `CreateMutexW(None, False, MUTEX)`: no security of its own, not owned.
pub fn hold(name: &MutexName) -> io::Result<Held> {
    let text = wide(name.name());
    // SAFETY: plain calls; the handle is owned by Held. (The error is cleared first: CreateMutexW sets it only when
    // the mutex was there already.)
    unsafe {
        SetLastError(WIN32_ERROR(0));
        let handle = Handle(CreateMutexW(None, false, PCWSTR(text.as_ptr()))?);
        Ok(Held { _handle: handle, existed: GetLastError() == ERROR_ALREADY_EXISTS })
    }
}

/// Whether a program holds the mutex, asked as Setup asks (Inno Setup's CheckForMutexes: OpenMutex with
/// SYNCHRONIZE; from memory of Inno's source): true only when it opens.
pub fn held_by_any(name: &MutexName) -> bool {
    let text = wide(name.name());
    // SAFETY: plain call; the handle is closed at once.
    unsafe { OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, false, PCWSTR(text.as_ptr())).map(Handle).is_ok() }
}
