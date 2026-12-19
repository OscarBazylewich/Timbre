//! Small helpers over the windows crate: an owned handle, UTF-16 text, Windows' error numbers, milliseconds.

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

/// The Win32 error number in a windows-crate error (0 when it holds none).
pub(crate) fn code(e: &windows::core::Error) -> WIN32_ERROR {
    WIN32_ERROR::from_error(e).unwrap_or_default()
}

/// A wait in milliseconds for Windows: at least 1 (0 means "the default" to WaitNamedPipe), below INFINITE.
pub(crate) fn ms(d: Duration) -> u32 {
    d.as_millis().clamp(1, u128::from(u32::MAX - 1)) as u32
}
