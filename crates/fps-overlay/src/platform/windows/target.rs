//! The windows of other programs: listing them, the foreground one, and where a window is.

use std::collections::HashMap;
use std::ffi::c_void;

use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, POINT, RECT};
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
use windows::Win32::Graphics::Gdi::ClientToScreen;
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GA_ROOT, GW_OWNER, GWL_EXSTYLE, GetAncestor, GetClassNameW, GetClientRect,
    GetForegroundWindow, GetWindow, GetWindowLongPtrW, GetWindowTextW, GetWindowThreadProcessId,
    IsIconic, IsWindow, IsWindowVisible, WS_EX_TOOLWINDOW,
};
use windows::core::{BOOL, PWSTR};

use crate::platform::{ScreenRect, WindowInfo, WindowState};

/// Windows of the shell (desktop, taskbar, start menu, task switcher), never a game.
const SHELL_CLASSES: &[&str] = &[
    "Progman",
    "WorkerW",
    "Shell_TrayWnd",
    "Shell_SecondaryTrayWnd",
    "NotifyIconOverflowWindow",
    "TopLevelWindowForOverflowXamlIsland",
    "XamlExplorerHostIslandWindow",
    "Windows.UI.Core.CoreWindow",
    "ForegroundStaging",
    "MultitaskingViewFrame",
    "TaskListThumbnailWnd",
    "Shell_InputSwitchTopLevelWindow",
];

pub fn hwnd(raw: isize) -> HWND {
    HWND(raw as *mut c_void)
}

pub fn raw(hwnd: HWND) -> isize {
    hwnd.0 as isize
}

pub fn window_pid(hwnd: HWND) -> u32 {
    let mut pid = 0;
    // SAFETY: `pid` outlives the call.
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    pid
}

fn window_title(hwnd: HWND) -> String {
    let mut buffer = [0u16; 512];
    // SAFETY: the buffer is valid for its length.
    let len = unsafe { GetWindowTextW(hwnd, &mut buffer) };
    String::from_utf16_lossy(&buffer[..len.max(0) as usize])
}

fn class_name(hwnd: HWND) -> String {
    let mut buffer = [0u16; 256];
    // SAFETY: the buffer is valid for its length.
    let len = unsafe { GetClassNameW(hwnd, &mut buffer) };
    String::from_utf16_lossy(&buffer[..len.max(0) as usize])
}

fn is_cloaked(hwnd: HWND) -> bool {
    let mut cloaked: u32 = 0;
    // SAFETY: `cloaked` is a u32, the size the attribute takes.
    let read = unsafe {
        DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED,
            (&raw mut cloaked).cast(),
            size_of::<u32>() as u32,
        )
    };
    read.is_ok() && cloaked != 0
}

fn is_shell(hwnd: HWND) -> bool {
    let class = class_name(hwnd);
    SHELL_CLASSES.contains(&class.as_str())
}

pub fn is_window(raw_hwnd: isize) -> bool {
    // SAFETY: IsWindow accepts any value.
    raw_hwnd != 0 && unsafe { IsWindow(Some(hwnd(raw_hwnd))) }.as_bool()
}

/// The client area of `hwnd` on the screen, in physical pixels.
fn client_rect(hwnd: HWND) -> Option<ScreenRect> {
    let mut rect = RECT::default();
    let mut origin = POINT::default();
    // SAFETY: both out-parameters outlive the calls.
    unsafe {
        GetClientRect(hwnd, &mut rect).ok()?;
        if !ClientToScreen(hwnd, &mut origin).as_bool() {
            return None;
        }
    }
    Some(ScreenRect {
        left: origin.x,
        top: origin.y,
        right: origin.x + (rect.right - rect.left),
        bottom: origin.y + (rect.bottom - rect.top),
    })
}

/// A window the user would recognise as an application window.
fn is_app_window(hwnd: HWND) -> bool {
    // SAFETY: read-only queries on a window handle from EnumWindows.
    unsafe {
        if !IsWindowVisible(hwnd).as_bool() || is_cloaked(hwnd) {
            return false;
        }
        if GetWindow(hwnd, GW_OWNER).is_ok_and(|owner| !owner.is_invalid()) {
            return false;
        }
        let ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
        if ex_style & WS_EX_TOOLWINDOW.0 != 0 {
            return false;
        }
    }
    if window_title(hwnd).trim().is_empty() || is_shell(hwnd) {
        return false;
    }
    client_rect(hwnd).is_some_and(|r| r.right > r.left && r.bottom > r.top)
}

unsafe extern "system" fn collect(hwnd: HWND, list: LPARAM) -> BOOL {
    // SAFETY: `list` is the `Vec` passed to EnumWindows below, alive during the enumeration.
    let list = unsafe { &mut *(list.0 as *mut Vec<HWND>) };
    list.push(hwnd);
    BOOL(1)
}

pub struct Windows {
    own_pid: u32,
    names: HashMap<u32, String>,
}

impl Windows {
    pub fn new() -> Windows {
        Windows {
            own_pid: std::process::id(),
            names: HashMap::new(),
        }
    }

    /// The executable name of `pid`, such as `game.exe`.
    fn process_name(&mut self, pid: u32) -> String {
        if self.names.len() > 512 {
            self.names.clear();
        }
        if let Some(name) = self.names.get(&pid) {
            return name.clone();
        }
        let mut name = format!("PID {pid}");
        // SAFETY: the handle is closed below; the buffer is valid for `size` characters.
        unsafe {
            if let Ok(process) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
                let mut buffer = [0u16; 1024];
                let mut size = buffer.len() as u32;
                if QueryFullProcessImageNameW(
                    process,
                    PROCESS_NAME_WIN32,
                    PWSTR(buffer.as_mut_ptr()),
                    &mut size,
                )
                .is_ok()
                {
                    let path = String::from_utf16_lossy(&buffer[..size as usize]);
                    if let Some(file) = path.rsplit(['\\', '/']).next() {
                        name = file.to_string();
                    }
                }
                let _ = CloseHandle(process);
            }
        }
        self.names.insert(pid, name.clone());
        name
    }

    fn info(&mut self, hwnd: HWND) -> Option<WindowInfo> {
        let pid = window_pid(hwnd);
        if pid == 0 || pid == self.own_pid {
            return None;
        }
        Some(WindowInfo {
            hwnd: raw(hwnd),
            pid,
            exe: self.process_name(pid),
            title: window_title(hwnd),
        })
    }

    /// Application windows, front to back, one per process.
    pub fn list(&mut self) -> Vec<WindowInfo> {
        let mut handles: Vec<HWND> = Vec::new();
        // SAFETY: `collect` only pushes into `handles`, which outlives the call.
        unsafe {
            let _ = EnumWindows(Some(collect), LPARAM((&raw mut handles) as isize));
        }
        let mut seen = std::collections::HashSet::new();
        let mut list = Vec::new();
        for hwnd in handles {
            if !is_app_window(hwnd) {
                continue;
            }
            if let Some(info) = self.info(hwnd)
                && seen.insert(info.pid)
            {
                list.push(info);
            }
        }
        list
    }

    /// The window in front, unless it is ours or the shell's.
    pub fn foreground(&mut self) -> Option<WindowInfo> {
        // SAFETY: read-only queries.
        let root = unsafe {
            let window = GetForegroundWindow();
            if window.is_invalid() {
                return None;
            }
            GetAncestor(window, GA_ROOT)
        };
        if root.is_invalid() || is_shell(root) {
            return None;
        }
        self.info(root)
    }

    /// A window of the program `exe`, the foreground one if it is.
    pub fn find_exe(&mut self, exe: &str) -> Option<WindowInfo> {
        if let Some(front) = self.foreground()
            && front.exe.eq_ignore_ascii_case(exe)
        {
            return Some(front);
        }
        self.list()
            .into_iter()
            .find(|w| w.exe.eq_ignore_ascii_case(exe))
    }

    pub fn state(&self, raw_hwnd: isize) -> Option<WindowState> {
        if !is_window(raw_hwnd) {
            return None;
        }
        let window = hwnd(raw_hwnd);
        // SAFETY: read-only queries on a live window.
        let (minimized, front) = unsafe { (IsIconic(window).as_bool(), GetForegroundWindow()) };
        let foreground = !front.is_invalid() && window_pid(front) == window_pid(window);
        let rect = client_rect(window)?;
        Some(WindowState {
            rect,
            minimized,
            foreground,
        })
    }

    pub fn dpi_scale(&self, raw_hwnd: isize) -> f32 {
        if !is_window(raw_hwnd) {
            return 1.0;
        }
        // SAFETY: a live window.
        let dpi = unsafe { GetDpiForWindow(hwnd(raw_hwnd)) };
        if dpi == 0 { 1.0 } else { dpi as f32 / 96.0 }
    }
}
