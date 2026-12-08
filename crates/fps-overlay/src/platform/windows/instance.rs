//! One running copy: a second launch signals the first to show its settings, then exits.

use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::mpsc::Sender;

use cpui::Waker;
use windows::Win32::Foundation::{
    CloseHandle, ERROR_ACCESS_DENIED, ERROR_ALREADY_EXISTS, GetLastError, HANDLE, HLOCAL,
    LocalFree, WAIT_ABANDONED, WAIT_OBJECT_0,
};
use windows::Win32::Security::Authorization::{
    ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
};
use windows::Win32::Security::{PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES};
use windows::Win32::System::Threading::{
    CreateEventW, CreateMutexW, EVENT_MODIFY_STATE, INFINITE, OpenEventW, SetEvent,
    WaitForSingleObject,
};
use windows::core::w;

use crate::platform::AppEvent;

/// The event a second launch sets.
static ACTIVATE: AtomicIsize = AtomicIsize::new(0);

/// Holds the single-instance mutex for the life of the program.
pub struct Instance {
    _mutex: isize,
}

/// The argument of a copy started by [`super::restart_as_admin`]: it waits for the copy that
/// started it to exit instead of handing over to it.
pub const RESTARTED: &str = "--restarted";

/// Lets every program of the user's session open the objects, whether it runs with administrator
/// rights or not (the medium integrity label, no write up): a copy started by the user can then
/// reach one that was restarted as administrator. `Local\` objects are seen only in the session.
struct Access {
    descriptor: PSECURITY_DESCRIPTOR,
    attributes: SECURITY_ATTRIBUTES,
}

impl Access {
    fn new() -> Option<Access> {
        let mut descriptor = PSECURITY_DESCRIPTOR::default();
        // SAFETY: a constant descriptor string; the result is freed in `Drop`.
        unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                w!("D:(A;;GA;;;AU)S:(ML;;NW;;;ME)"),
                SDDL_REVISION_1,
                &mut descriptor,
                None,
            )
            .ok()?;
        }
        Some(Access {
            descriptor,
            attributes: SECURITY_ATTRIBUTES {
                nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
                lpSecurityDescriptor: descriptor.0,
                bInheritHandle: false.into(),
            },
        })
    }
}

impl Drop for Access {
    fn drop(&mut self) {
        // SAFETY: allocated by `ConvertStringSecurityDescriptorToSecurityDescriptorW`.
        unsafe {
            let _ = LocalFree(Some(HLOCAL(self.descriptor.0)));
        }
    }
}

pub fn single_instance() -> Option<Instance> {
    let restarted = std::env::args().any(|arg| arg == RESTARTED);
    let access = Access::new();
    let attributes = access.as_ref().map(|a| &raw const a.attributes);
    // SAFETY: named kernel objects with valid names; handles are closed or kept on purpose.
    unsafe {
        // Owned by this thread for the life of the program: it is abandoned when the program
        // ends, which a restarted copy waits for. Refused access means a copy with more rights
        // runs (one made before objects were shared): there is nothing to tell it.
        let name = w!("Local\\FpsOverlay.SingleInstance.7c1d2b");
        let mutex = match CreateMutexW(attributes, true, name) {
            Ok(mutex) => mutex,
            Err(error) if error.code() == ERROR_ACCESS_DENIED.to_hresult() => return None,
            Err(_) => CreateMutexW(None, true, name).ok()?,
        };
        if GetLastError() == ERROR_ALREADY_EXISTS && restarted {
            let waited = WaitForSingleObject(mutex, 15_000);
            if waited != WAIT_OBJECT_0 && waited != WAIT_ABANDONED {
                let _ = CloseHandle(mutex);
                return None;
            }
        } else if GetLastError() == ERROR_ALREADY_EXISTS {
            if let Ok(event) = OpenEventW(
                EVENT_MODIFY_STATE,
                false,
                w!("Local\\FpsOverlay.Activate.7c1d2b"),
            ) {
                let _ = SetEvent(event);
                let _ = CloseHandle(event);
            }
            let _ = CloseHandle(mutex);
            return None;
        }
        if let Ok(event) = CreateEventW(
            attributes,
            false,
            false,
            w!("Local\\FpsOverlay.Activate.7c1d2b"),
        ) {
            ACTIVATE.store(event.0 as isize, Ordering::Relaxed);
        }
        Some(Instance {
            _mutex: mutex.0 as isize,
        })
    }
}

/// Opens the settings whenever another launch asks for it.
pub fn listen(events: Sender<AppEvent>, waker: Waker) {
    let raw = ACTIVATE.load(Ordering::Relaxed);
    if raw == 0 {
        return;
    }
    std::thread::Builder::new()
        .name("activation".into())
        .spawn(move || {
            loop {
                // SAFETY: the event handle stays open for the life of the program.
                let result = unsafe { WaitForSingleObject(HANDLE(raw as *mut _), INFINITE) };
                if result != WAIT_OBJECT_0 || events.send(AppEvent::OpenSettings).is_err() {
                    break;
                }
                waker.wake();
            }
        })
        .ok();
}
