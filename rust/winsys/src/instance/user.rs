//! The same-user check (start.py's _same_user): whether a process runs as this Windows user, by its token's user.

use std::io;

use windows::Win32::Foundation::HANDLE;
use windows::Win32::Security::Authorization::ConvertSidToStringSidW;
use windows::Win32::Security::{
    EqualSid, GetTokenInformation, PSID, TOKEN_PRIMARY_GROUP, TOKEN_QUERY, TOKEN_USER, TokenPrimaryGroup, TokenUser,
};
use windows::Win32::System::Threading::{
    GetCurrentProcess, OpenProcess, OpenProcessToken, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::core::PWSTR;

use crate::win::{Handle, take_local_text};

/// Whether `process` runs as this Windows user: its token's user against this process's (start.py compares the two
/// as SID text; EqualSid says the same). False when it can't be told: another user's process or token can't be
/// opened, and a channel served by another user's program is not this app (SH-ST-03).
pub fn same_user(process: HANDLE) -> bool {
    let (Some(theirs), Some(mine)) = (token_info(process, TokenUser), token_info(current(), TokenUser)) else {
        return false;
    };
    // SAFETY: both buffers hold a TOKEN_USER, whose SID points inside its own buffer.
    unsafe { EqualSid(user_sid(&theirs), user_sid(&mine)).is_ok() }
}

/// The same for a process id (start.py's `_same_user(pid)`): false when that process can't be opened.
pub fn same_user_pid(pid: u32) -> bool {
    // SAFETY: plain call; the handle is owned below.
    match unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) } {
        Ok(h) => {
            let process = Handle(h);
            same_user(process.0)
        }
        Err(_) => false,
    }
}

/// This user's SID and primary group as text (S-1-5-…), for the channel's security.
pub fn user_and_group() -> io::Result<(String, String)> {
    let not_read = || io::Error::other("this process's token couldn't be read");
    let user = token_info(current(), TokenUser).ok_or_else(not_read)?;
    let group = token_info(current(), TokenPrimaryGroup).ok_or_else(not_read)?;
    // SAFETY: the buffers hold a TOKEN_USER and a TOKEN_PRIMARY_GROUP whose SIDs point inside them.
    let group_sid = unsafe { (*group.as_ptr().cast::<TOKEN_PRIMARY_GROUP>()).PrimaryGroup };
    Ok((sid_text(user_sid(&user)).ok_or_else(not_read)?, sid_text(group_sid).ok_or_else(not_read)?))
}

fn current() -> HANDLE {
    // SAFETY: the pseudo handle of this process: nothing to close.
    unsafe { GetCurrentProcess() }
}

/// A token's information (TokenUser, TokenPrimaryGroup), in a buffer aligned for the pointers inside it.
fn token_info(process: HANDLE, class: windows::Win32::Security::TOKEN_INFORMATION_CLASS) -> Option<Vec<u64>> {
    let mut token = HANDLE::default();
    // SAFETY: plain calls; the token is owned below and the buffer is as large as Windows asked.
    unsafe {
        OpenProcessToken(process, TOKEN_QUERY, &mut token).ok()?;
        let token = Handle(token);
        let mut size = 0u32;
        let _ = GetTokenInformation(token.0, class, None, 0, &mut size);
        let mut buf = vec![0u64; (size as usize).div_ceil(8)];
        GetTokenInformation(token.0, class, Some(buf.as_mut_ptr().cast()), size, &mut size).ok()?;
        Some(buf)
    }
}

fn user_sid(token_user: &[u64]) -> PSID {
    // SAFETY: the buffer holds a TOKEN_USER (token_info with TokenUser).
    unsafe { (*token_user.as_ptr().cast::<TOKEN_USER>()).User.Sid }
}

fn sid_text(sid: PSID) -> Option<String> {
    let mut text = PWSTR::null();
    // SAFETY: a valid SID; Windows allocates the text, which take_local_text frees.
    unsafe {
        ConvertSidToStringSidW(sid, &mut text).ok()?;
        take_local_text(text)
    }
}
