//! What the app needs from the operating system: the frame-time capture, the windows of other
//! programs, the tray icon, global hotkeys and a few touches to the overlay window.
//!
//! Windows is the real implementation. Elsewhere a demo stands in, feeding synthetic frames for a
//! pretend game, so the interface can be developed and checked on any desktop.

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use self::windows::*;

#[cfg(not(windows))]
mod demo;
#[cfg(not(windows))]
pub use self::demo::*;

/// Requests from the tray menu, hotkeys and a second launch.
#[cfg_attr(not(windows), allow(dead_code))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppEvent {
    OpenSettings,
    ToggleOverlay,
    ToggleClickThrough,
    ToggleTopmost,
    /// The answer to a restart with administrator rights: whether the elevated copy started.
    AdminRestart(bool),
    Quit,
}

/// State of the frame-time capture.
#[cfg_attr(not(windows), allow(dead_code))]
#[derive(Debug, Clone, PartialEq)]
pub enum CaptureStatus {
    Starting,
    Running,
    /// Tracing was refused: the program needs administrator rights (or the user membership of
    /// the Performance Log Users group).
    NeedsAdmin,
    Failed(String),
}

/// A top-level window of another program.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowInfo {
    /// The native handle, as an integer.
    pub hwnd: isize,
    pub pid: u32,
    /// Executable file name, such as `game.exe`.
    pub exe: String,
    pub title: String,
}

/// A rectangle on the screen in physical pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScreenRect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

/// Where a window is and whether it is in front.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WindowState {
    /// The client area (the game's picture, without a title bar).
    pub rect: ScreenRect,
    pub minimized: bool,
    /// The window, or another window of its process, has the keyboard.
    pub foreground: bool,
}
