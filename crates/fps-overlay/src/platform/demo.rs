//! Stand-in for platforms other than Windows: a pretend game rendering at about 144 FPS with an
//! occasional stutter, so the overlay and the settings window can be run and checked anywhere.

use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use cpui::Waker;
use fps_core::{AppSettings, FrameMetric, FrameSample, StatsHub};

use super::{AppEvent, CaptureStatus, ScreenRect, WindowInfo, WindowState};
use crate::app::now_ms;

const GAME_PID: u32 = 4242;

pub struct Platform {
    windows: Vec<WindowInfo>,
}

/// No single-instance check outside Windows.
pub fn single_instance() -> Option<()> {
    Some(())
}

pub fn elevate_at_start() -> bool {
    false
}

/// `FPS_OVERLAY_DEMO_NEEDS_ADMIN=1` shows the settings as when the capture lacks the rights.
fn pretend_needs_admin() -> bool {
    std::env::var_os("FPS_OVERLAY_DEMO_NEEDS_ADMIN").is_some()
}

pub fn is_elevated() -> bool {
    !pretend_needs_admin()
}

pub fn restart_as_admin() -> bool {
    false
}

pub fn fatal(message: &str) {
    eprintln!("{message}");
}

pub fn hotkey_is_valid(text: &str) -> bool {
    !text.trim().is_empty()
}

pub fn open_folder(path: &std::path::Path) {
    let _ = std::process::Command::new("xdg-open").arg(path).spawn();
}

impl Platform {
    pub fn start(
        _events: Sender<AppEvent>,
        _waker: Waker,
        stats: Arc<Mutex<StatsHub>>,
        _settings: &AppSettings,
    ) -> Platform {
        std::thread::spawn(move || {
            let mut seed = 0x2545_f491_4f6c_dd1du64;
            let mut random = move || {
                seed ^= seed << 13;
                seed ^= seed >> 7;
                seed ^= seed << 17;
                (seed % 10_000) as f64 / 10_000.0
            };
            loop {
                let stutter = random() < 0.01;
                let frame_ms = if stutter {
                    18.0 + random() * 20.0
                } else {
                    6.4 + random() * 1.6
                };
                std::thread::sleep(Duration::from_secs_f64(frame_ms / 1000.0));
                let sample = FrameSample {
                    pid: GAME_PID,
                    swapchain: 1,
                    frame_ms,
                };
                if let Ok(mut stats) = stats.lock() {
                    stats.push(sample, now_ms());
                }
            }
        });
        let window = |hwnd, pid, exe: &str, title: &str| WindowInfo {
            hwnd,
            pid,
            exe: exe.into(),
            title: title.into(),
        };
        Platform {
            windows: vec![
                window(1, GAME_PID, "demo-game.exe", "Demo Game (演示)"),
                window(2, 77, "browser.exe", "新标签页 - Browser"),
                window(3, 78, "editor.exe", "notes.txt - Editor"),
            ],
        }
    }

    pub fn capture_status(&self) -> CaptureStatus {
        if pretend_needs_admin() {
            CaptureStatus::NeedsAdmin
        } else {
            CaptureStatus::Running
        }
    }

    pub fn set_frame_metric(&self, _metric: FrameMetric) {}

    pub fn windows(&mut self) -> Vec<WindowInfo> {
        self.windows.clone()
    }

    pub fn foreground(&mut self) -> Option<WindowInfo> {
        self.windows.first().cloned()
    }

    pub fn find_exe(&mut self, exe: &str) -> Option<WindowInfo> {
        self.windows
            .iter()
            .find(|w| w.exe.eq_ignore_ascii_case(exe))
            .cloned()
    }

    pub fn window_state(&self, _hwnd: isize) -> Option<WindowState> {
        Some(WindowState {
            rect: ScreenRect {
                left: 60,
                top: 60,
                right: 1340,
                bottom: 780,
            },
            minimized: false,
            foreground: true,
        })
    }

    pub fn dpi_scale(&self, _hwnd: isize) -> f32 {
        1.0
    }

    pub fn watch_target(&mut self, _target: Option<&WindowInfo>) {}

    pub fn own_window_is_foreground(&self) -> bool {
        false
    }

    pub fn sync_menu(&self, _settings: &AppSettings) {}

    pub fn set_hotkeys(&mut self, _settings: &AppSettings) -> Result<(), String> {
        Ok(())
    }

    pub fn tune_overlay(&mut self, _title: &str, _topmost: bool) {}

    pub fn shutdown(&mut self) {}
}
