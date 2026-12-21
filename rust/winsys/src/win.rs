//! Small helpers over the windows crate (an owned handle, UTF-16 text, Windows' error numbers, milliseconds), and the
//! one rule for what could reach the copy of AutoEQ Studio you run.

use std::io;
use std::time::Duration;

use windows::Win32::Foundation::{CloseHandle, HANDLE, HLOCAL, LocalFree, WIN32_ERROR};
use windows::core::PWSTR;

/// A kernel handle closed when dropped. Windows lets any thread use a handle, so it may cross threads.
pub(crate) struct Handle(pub HANDLE);

// SAFETY: a kernel handle is a process-wide number; Windows serialises what is done with it.
unsafe impl Send for Handle {}

impl Drop for Handle {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            // SAFETY: this wrapper owns the handle and closes it once.
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }
}

/// Text as Windows takes it: UTF-16 with an ending zero.
pub(crate) fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Text Windows gave in memory of its own (LocalAlloc), read and given back.
///
/// # Safety
/// `text` is null or a zero-ended UTF-16 string from LocalAlloc that nothing else frees.
pub(crate) unsafe fn take_local_text(text: PWSTR) -> Option<String> {
    if text.is_null() {
        return None;
    }
    // SAFETY: the caller's promise.
    unsafe {
        let out = text.to_string().ok();
        LocalFree(Some(HLOCAL(text.0.cast())));
        out
    }
}

/// Text Windows gave in COM's memory (CoTaskMemAlloc), read and given back.
///
/// # Safety
/// `text` is null or a zero-ended UTF-16 string from CoTaskMemAlloc that nothing else frees.
pub(crate) unsafe fn take_com_text(text: PWSTR) -> Option<String> {
    if text.is_null() {
        return None;
    }
    // SAFETY: the caller's promise.
    unsafe {
        let out = text.to_string().ok();
        windows::Win32::System::Com::CoTaskMemFree(Some(text.0 as *const _));
        out
    }
}

/// The Win32 error number in a windows-crate error (0 when it holds none).
pub(crate) fn code(e: &windows::core::Error) -> WIN32_ERROR {
    WIN32_ERROR::from_error(e).unwrap_or_default()
}

/// A windows-crate error as an io::Error that keeps Windows' number (so base::words can say it as Python did).
pub(crate) fn io_error(e: &windows::core::Error) -> io::Error {
    match WIN32_ERROR::from_error(e) {
        Some(c) if c.0 != 0 => io::Error::from_raw_os_error(c.0 as i32),
        _ => io::Error::other(e.message()),
    }
}

/// A wait in milliseconds for Windows: at least 1 (0 means "the default" to WaitNamedPipe), below INFINITE.
pub(crate) fn ms(d: Duration) -> u32 {
    d.as_millis().clamp(1, u128::from(u32::MAX - 1)) as u32
}

/// Whether winsys may reach what the copy of AutoEQ Studio you run holds: the one-copy channel and mutex of 1.7.17,
/// the hotkeys of your settings, the registry's Run value. Not while the tests' guard is on (a test binary, or a test
/// copy of the app), and not in a debug build: until the switch-over a build made while working on the app must never
/// reach your running 1.7.17 (the main session's rule for debug builds, plan 5.3).
pub(crate) fn real_allowed() -> bool {
    !base::guard::is_on() && !cfg!(debug_assertions)
}

/// The error for an attempt `real_allowed` refuses: recorded by the tests' guard when it is on (so the test that tried
/// fails at its end), else a plain refusal of a debug build.
pub(crate) fn refused(what: &str) -> io::Error {
    if base::guard::is_on() {
        base::guard::refuse(what)
    } else {
        io::Error::new(
            io::ErrorKind::PermissionDenied,
            format!("winsys: {what} (refused in a build made for working on the app)"),
        )
    }
}
