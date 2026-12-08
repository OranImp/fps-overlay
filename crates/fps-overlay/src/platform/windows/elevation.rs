//! Administrator rights. Frame times come from Event Tracing for Windows, which needs an
//! elevated process or a member of the Performance Log Users group. The program starts with the
//! user's rights and asks for more (the UAC prompt) only when it needs them.

use std::sync::OnceLock;

use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::Security::{
    CheckTokenMembership, CreateWellKnownSid, GetTokenInformation, PSID, SECURITY_MAX_SID_SIZE,
    TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation, WinBuiltinPerfLoggingUsersSid,
};
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, SW_SHOWNORMAL};
use windows::core::{HSTRING, w};

use super::instance::RESTARTED;
use super::target::window_pid;

/// Whether this process runs with administrator rights (fixed for its life).
pub fn is_elevated() -> bool {
    static ELEVATED: OnceLock<bool> = OnceLock::new();
    *ELEVATED.get_or_init(query_elevation)
}

fn query_elevation() -> bool {
    // SAFETY: a query on this process's own token, closed afterwards.
    unsafe {
        let mut token = HANDLE::default();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token).is_err() {
            return false;
        }
        let mut elevation = TOKEN_ELEVATION::default();
        let mut size = 0;
        let ok = GetTokenInformation(
            token,
            TokenElevation,
            Some((&raw mut elevation).cast()),
            size_of::<TOKEN_ELEVATION>() as u32,
            &mut size,
        )
        .is_ok();
        let _ = CloseHandle(token);
        ok && elevation.TokenIsElevated != 0
    }
}

/// Whether the user is in the Performance Log Users group, whose members may trace without
/// administrator rights (from their next sign-in after joining).
fn is_perf_log_user() -> bool {
    let mut sid = [0u8; SECURITY_MAX_SID_SIZE as usize];
    let mut size = sid.len() as u32;
    let psid = PSID(sid.as_mut_ptr().cast());
    let mut member = windows::core::BOOL::default();
    // SAFETY: the buffer holds the largest SID; the membership check reads the thread's token.
    unsafe {
        CreateWellKnownSid(WinBuiltinPerfLoggingUsersSid, None, Some(psid), &mut size).is_ok()
            && CheckTokenMembership(None, psid, &mut member).is_ok()
            && member.as_bool()
    }
}

/// Whether this process may start a trace session.
pub fn can_trace() -> bool {
    is_elevated() || is_perf_log_user()
}

/// Starts a copy of the program with administrator rights, which takes over once this one exits.
/// Returns `false` when it could not start, as when the user declined the UAC prompt.
pub fn restart_as_admin() -> bool {
    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    // The UAC prompt comes to the front only when its owner is a window in front.
    // SAFETY: read-only query.
    let front = unsafe { GetForegroundWindow() };
    let owner = (!front.is_invalid() && window_pid(front) == std::process::id()).then_some(front);
    // SAFETY: valid strings for the duration of the call.
    let result = unsafe {
        ShellExecuteW(
            owner,
            w!("runas"),
            &HSTRING::from(exe.as_os_str()),
            &HSTRING::from(RESTARTED),
            None,
            SW_SHOWNORMAL,
        )
    };
    // Values above 32 mean success.
    result.0 as usize > 32
}

/// At start-up, when tracing needs rights this copy lacks: starts an elevated copy. Returns
/// `true` when it started and this copy should exit; when the user declines, this copy runs on
/// and the settings explain what is missing.
pub fn elevate_at_start() -> bool {
    let restarted = std::env::args().any(|arg| arg == RESTARTED);
    !restarted && !can_trace() && restart_as_admin()
}
