//! The Windows implementation of the platform layer.

mod capture;
mod elevation;
mod hotkeys;
mod instance;
mod target;
mod tray;

use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex, OnceLock};

use cpui::Waker;
use fps_core::{AppSettings, FrameMetric, StatsHub};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows::Win32::UI::WindowsAndMessaging::{
    EVENT_OBJECT_LOCATIONCHANGE, EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_MINIMIZEEND,
    EVENT_SYSTEM_MINIMIZESTART, FindWindowW, GWL_EXSTYLE, GetForegroundWindow, GetWindowLongPtrW,
    HWND_TOPMOST, MB_ICONERROR, MB_OK, MessageBoxW, OBJID_WINDOW, SWP_NOACTIVATE, SWP_NOMOVE,
    SWP_NOOWNERZORDER, SWP_NOSIZE, SetWindowLongPtrW, SetWindowPos, WINEVENT_OUTOFCONTEXT,
    WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
};
use windows::core::{HSTRING, PCWSTR, w};

pub use elevation::{elevate_at_start, is_elevated, restart_as_admin};
pub use instance::single_instance;

use super::{AppEvent, CaptureStatus, WindowInfo, WindowState};
use capture::Capture;
use target::{Windows, hwnd, is_window, raw, window_pid};

/// Wakes the app from the window-event hooks, which run on the UI thread.
static WAKER: OnceLock<Waker> = OnceLock::new();
/// The target window, whose moves are followed.
static TARGET_HWND: AtomicIsize = AtomicIsize::new(0);

unsafe extern "system" fn on_window_event(
    _hook: HWINEVENTHOOK,
    event: u32,
    window: HWND,
    object: i32,
    _child: i32,
    _thread: u32,
    _time: u32,
) {
    let relevant = match event {
        EVENT_SYSTEM_FOREGROUND | EVENT_SYSTEM_MINIMIZESTART | EVENT_SYSTEM_MINIMIZEEND => true,
        EVENT_OBJECT_LOCATIONCHANGE => {
            object == OBJID_WINDOW.0 && raw(window) == TARGET_HWND.load(Ordering::Relaxed)
        }
        _ => false,
    };
    if relevant && let Some(waker) = WAKER.get() {
        waker.wake();
    }
}

fn hook(first: u32, last: u32, pid: u32) -> Option<isize> {
    // SAFETY: an out-of-context hook with a static callback; unhooked in `Drop`/`watch_target`.
    let hook = unsafe {
        SetWinEventHook(
            first,
            last,
            None,
            Some(on_window_event),
            pid,
            0,
            WINEVENT_OUTOFCONTEXT,
        )
    };
    (!hook.is_invalid()).then_some(hook.0 as isize)
}

fn unhook(hook: isize) {
    // SAFETY: a hook from `SetWinEventHook`, unhooked once.
    unsafe {
        let _ = UnhookWinEvent(HWINEVENTHOOK(hook as *mut _));
    }
}

pub fn fatal(message: &str) {
    // SAFETY: valid strings for the duration of the call.
    unsafe {
        MessageBoxW(
            None,
            &HSTRING::from(message),
            w!("FPS Overlay"),
            MB_OK | MB_ICONERROR,
        );
    }
}

pub fn hotkey_is_valid(text: &str) -> bool {
    hotkeys::parse(text).is_some()
}

pub fn open_folder(path: &std::path::Path) {
    let _ = std::process::Command::new("explorer.exe").arg(path).spawn();
}

pub struct Platform {
    capture: Capture,
    windows: Windows,
    tray: Option<tray::Tray>,
    hotkeys: Option<hotkeys::Hotkeys>,
    hooks: Vec<isize>,
    location_hook: Option<isize>,
    overlay: Option<isize>,
    own_pid: u32,
}

impl Platform {
    pub fn start(
        events: Sender<AppEvent>,
        waker: Waker,
        stats: Arc<Mutex<StatsHub>>,
        settings: &AppSettings,
    ) -> Platform {
        let _ = WAKER.set(waker.clone());
        let hooks = [
            hook(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND, 0),
            hook(EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND, 0),
        ]
        .into_iter()
        .flatten()
        .collect();
        instance::listen(events.clone(), waker.clone());
        let tray = tray::Tray::create(events.clone(), waker.clone(), settings)
            .map_err(|e| eprintln!("tray icon: {e}"))
            .ok();
        let hotkeys = hotkeys::Hotkeys::new(events, waker)
            .map_err(|e| eprintln!("hotkeys: {e}"))
            .ok();
        Platform {
            capture: Capture::start(stats, settings.frame_metric),
            windows: Windows::new(),
            tray,
            hotkeys,
            hooks,
            location_hook: None,
            overlay: None,
            own_pid: std::process::id(),
        }
    }

    pub fn capture_status(&self) -> CaptureStatus {
        self.capture.status()
    }

    pub fn set_frame_metric(&self, metric: FrameMetric) {
        self.capture.set_metric(metric);
    }

    pub fn windows(&mut self) -> Vec<WindowInfo> {
        self.windows.list()
    }

    pub fn foreground(&mut self) -> Option<WindowInfo> {
        self.windows.foreground()
    }

    pub fn find_exe(&mut self, exe: &str) -> Option<WindowInfo> {
        self.windows.find_exe(exe)
    }

    pub fn window_state(&self, hwnd: isize) -> Option<WindowState> {
        self.windows.state(hwnd)
    }

    pub fn dpi_scale(&self, hwnd: isize) -> f32 {
        self.windows.dpi_scale(hwnd)
    }

    /// Follows the moves of `target`'s window (events of its process only).
    pub fn watch_target(&mut self, target: Option<&WindowInfo>) {
        if let Some(old) = self.location_hook.take() {
            unhook(old);
        }
        TARGET_HWND.store(target.map_or(0, |t| t.hwnd), Ordering::Relaxed);
        if let Some(target) = target {
            self.location_hook = hook(
                EVENT_OBJECT_LOCATIONCHANGE,
                EVENT_OBJECT_LOCATIONCHANGE,
                target.pid,
            );
        }
    }

    pub fn own_window_is_foreground(&self) -> bool {
        // SAFETY: read-only query.
        let front = unsafe { GetForegroundWindow() };
        !front.is_invalid() && window_pid(front) == self.own_pid
    }

    pub fn sync_menu(&self, settings: &AppSettings) {
        if let Some(tray) = &self.tray {
            tray.sync(settings);
        }
    }

    pub fn set_hotkeys(&mut self, settings: &AppSettings) -> Result<(), String> {
        match &mut self.hotkeys {
            Some(hotkeys) => hotkeys.apply(settings),
            None if settings.hotkeys_enabled => Err("无法注册全局快捷键".into()),
            None => Ok(()),
        }
    }

    /// Keeps the overlay out of Alt+Tab, never activated by a click, and above other windows.
    pub fn tune_overlay(&mut self, title: &str, topmost: bool) {
        let found = match self.overlay.filter(|&h| is_window(h)) {
            Some(h) => Some(h),
            None => {
                // SAFETY: a valid title string; the result is checked to be ours.
                let h = unsafe { FindWindowW(PCWSTR::null(), &HSTRING::from(title)) }.ok();
                h.filter(|&h| !h.is_invalid() && window_pid(h) == self.own_pid)
                    .map(raw)
            }
        };
        self.overlay = found;
        let Some(raw_hwnd) = found else { return };
        let window = hwnd(raw_hwnd);
        // SAFETY: style and z-order changes on our own live window.
        unsafe {
            let style = GetWindowLongPtrW(window, GWL_EXSTYLE);
            let wanted = style | (WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0) as isize;
            if wanted != style {
                SetWindowLongPtrW(window, GWL_EXSTYLE, wanted);
            }
            if topmost {
                let _ = SetWindowPos(
                    window,
                    Some(HWND_TOPMOST),
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER,
                );
            }
        }
    }

    pub fn shutdown(&mut self) {
        self.capture.stop();
        self.tray = None;
        self.hotkeys = None;
        for hook in self.hooks.drain(..) {
            unhook(hook);
        }
        if let Some(hook) = self.location_hook.take() {
            unhook(hook);
        }
    }
}
