//! The application: state shared by the overlay and the settings window, and the background
//! work done in [`App::update`] (tray and hotkey requests, following the game window, refreshing
//! the statistics, saving the settings).

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use cpui::{App, AppControl, Appearance, Bitmap, Color, Locale, Options, Theme, Ui, Waker, Window};
use fps_core::settings::TargetMode;
use fps_core::{AppSettings, Snapshot, StatsHub};

use crate::platform::{self, AppEvent, CaptureStatus, Platform, WindowInfo, WindowState};
use crate::{fonts, overlay, settings_ui, store};

/// A target without a frame for this long shows "--" (PresentMon writes through a pipe that may
/// hold a few lines back, so this is generous).
const STALE_MS: u64 = 3000;
/// Processes silent for this long are forgotten.
const FORGET_MS: u64 = 15_000;
/// How often the overlay is put back on top and its window styles are checked.
const TUNE_EVERY: Duration = Duration::from_secs(2);
/// Settings are written once they have stopped changing for this long.
const SAVE_AFTER: Duration = Duration::from_millis(500);

pub const ACCENT: u32 = 0x14b8a6;

/// Milliseconds since the program started, the clock of the frame statistics.
pub fn now_ms() -> u64 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_millis() as u64
}

pub fn settings_window() -> Window {
    Window::named("settings")
}

pub fn app_icon() -> Option<Bitmap> {
    Bitmap::from_rgba(64, 64, &include_bytes!("../assets/icon-64.rgba")[..])
}

/// Theme, fonts and locale shared by every window.
pub fn shared_options() -> Options {
    let accent = Color::hex(ACCENT);
    let mut options = Options::new(crate::APP_NAME)
        .appearance(Appearance::System)
        .themes(
            Theme::light().with_accent(accent),
            Theme::dark().with_accent(accent),
        )
        .locale(Locale::zh_cn())
        .fonts(fonts::font_set());
    if let Some(icon) = app_icon() {
        options = options.icon(icon);
    }
    options
}

/// The overlay's numbers, `None` where there is nothing to show.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Readout {
    pub fps: Option<f64>,
    pub low1: Option<f64>,
    pub frame_ms: Option<f64>,
}

impl From<Option<Snapshot>> for Readout {
    fn from(snapshot: Option<Snapshot>) -> Readout {
        match snapshot {
            Some(s) => Readout {
                fps: Some(s.fps),
                low1: s.low1,
                frame_ms: Some(s.frame_ms),
            },
            None => Readout::default(),
        }
    }
}

/// Where the overlay window was last put, to tell the user's drags from our own moves.
#[derive(Debug, Default)]
pub struct OverlayPlacement {
    pub last_set: Option<(f32, f32)>,
    /// The scale factor when `last_set` was set: a move across monitors is not a drag.
    pub last_scale: Option<f32>,
    pub topmost_applied: Option<bool>,
}

pub struct FpsApp {
    pub settings: AppSettings,
    /// The settings as last applied to the platform and saved, to see what changed.
    applied: Option<AppSettings>,
    dirty_since: Option<Instant>,
    first_run: bool,
    pub platform: Option<Platform>,
    events: Receiver<AppEvent>,
    sender: Sender<AppEvent>,
    stats: Arc<Mutex<StatsHub>>,
    refresh_ms: Arc<AtomicU32>,
    stop_ticker: Arc<AtomicBool>,

    pub target: Option<WindowInfo>,
    pub target_state: Option<WindowState>,
    last_target_search: Option<Instant>,
    pub readout: Readout,
    /// Whether the target has drawn a frame recently.
    pub target_active: bool,
    last_snapshot: Option<Instant>,
    last_prune: Option<Instant>,
    last_tune: Option<Instant>,
    pub overlay_shown: bool,
    pub placement: OverlayPlacement,

    pub capture_status: CaptureStatus,
    pub hotkey_error: Option<String>,
    pub window_list: Vec<WindowInfo>,
    pub ui: settings_ui::State,
    /// A restart with administrator rights is waiting for the UAC prompt.
    pub restarting: bool,
    /// Why the last restart with administrator rights did not happen.
    pub restart_error: Option<String>,
    /// The settings opened once to say that administrator rights are missing.
    told_needs_admin: bool,
    quitting: bool,
}

impl FpsApp {
    pub fn new(settings: AppSettings, first_run: bool) -> FpsApp {
        let (sender, events) = channel();
        let window_secs = settings.stats_window_secs;
        let refresh = settings.refresh_ms;
        FpsApp {
            ui: settings_ui::State::new(&settings),
            settings,
            applied: None,
            dirty_since: None,
            first_run,
            platform: None,
            events,
            sender,
            stats: Arc::new(Mutex::new(StatsHub::new(window_secs))),
            refresh_ms: Arc::new(AtomicU32::new(refresh)),
            stop_ticker: Arc::new(AtomicBool::new(false)),
            target: None,
            target_state: None,
            last_target_search: None,
            readout: Readout::default(),
            target_active: false,
            last_snapshot: None,
            last_prune: None,
            last_tune: None,
            overlay_shown: false,
            placement: OverlayPlacement::default(),
            capture_status: CaptureStatus::Starting,
            hotkey_error: None,
            window_list: Vec::new(),
            restarting: false,
            restart_error: None,
            told_needs_admin: false,
            quitting: false,
        }
    }

    /// Asks for [`App::update`] to run soon, from a window's frame.
    pub fn request_quit(&mut self) {
        let _ = self.sender.send(AppEvent::Quit);
    }

    /// Starts a copy with administrator rights (the UAC prompt), which takes over once this one
    /// has exited. Waits for the prompt on another thread so the windows keep drawing.
    pub fn restart_as_admin(&mut self, waker: Waker) {
        if self.restarting {
            return;
        }
        self.restarting = true;
        self.restart_error = None;
        let sender = self.sender.clone();
        let started = std::thread::Builder::new()
            .name("elevate".into())
            .spawn(move || {
                let _ = sender.send(AppEvent::AdminRestart(platform::restart_as_admin()));
                waker.wake();
            });
        if started.is_err() {
            self.restarting = false;
        }
    }

    pub fn refresh_window_list(&mut self) {
        if let Some(platform) = &mut self.platform {
            self.window_list = platform.windows();
        }
    }

    fn start(&mut self, app: &mut AppControl<'_>) {
        let waker = app.waker();
        let platform = Platform::start(
            self.sender.clone(),
            waker.clone(),
            self.stats.clone(),
            &self.settings,
        );
        self.platform = Some(platform);

        // Wakes the app at the refresh rate, to update the numbers.
        let (refresh, stop) = (self.refresh_ms.clone(), self.stop_ticker.clone());
        std::thread::Builder::new()
            .name("ticker".into())
            .spawn(move || {
                while !stop.load(Ordering::Relaxed) {
                    std::thread::sleep(Duration::from_millis(u64::from(
                        refresh.load(Ordering::Relaxed),
                    )));
                    waker.wake();
                }
            })
            .ok();

        if self.first_run {
            if let Err(error) = store::save(&self.settings) {
                eprintln!("cannot save the settings: {error}");
            }
            self.open_settings(app);
        }
    }

    fn open_settings(&mut self, app: &mut AppControl<'_>) {
        if !app.windows().contains(&settings_window()) {
            self.refresh_window_list();
        }
        app.open_window(settings_window(), settings_ui::options());
        app.focus_window(settings_window());
    }

    fn handle_events(&mut self, app: &mut AppControl<'_>) {
        while let Ok(event) = self.events.try_recv() {
            match event {
                AppEvent::OpenSettings => self.open_settings(app),
                AppEvent::ToggleOverlay => self.settings.overlay_visible ^= true,
                AppEvent::ToggleClickThrough => self.settings.click_through ^= true,
                AppEvent::ToggleTopmost => self.settings.always_on_top ^= true,
                AppEvent::AdminRestart(started) => {
                    self.restarting = false;
                    if started {
                        self.quitting = true;
                    } else {
                        self.restart_error =
                            Some("未能以管理员身份重新启动（UAC 提示被取消？）。".into());
                    }
                }
                AppEvent::Quit => self.quitting = true,
            }
        }
    }

    /// Carries changed settings over to the platform and schedules a save.
    fn apply_settings(&mut self) {
        if self.applied.as_ref() == Some(&self.settings) {
            return;
        }
        let new = self.settings.clone();
        let old = self.applied.take();
        let changed = |pick: &dyn Fn(&AppSettings) -> String| {
            old.as_ref().is_none_or(|old| pick(old) != pick(&new))
        };

        if let Ok(mut stats) = self.stats.lock() {
            if changed(&|s| format!("{:?}", s.frame_metric)) {
                // Frames of the other metric must not mix into the window.
                *stats = StatsHub::new(new.stats_window_secs);
            } else if changed(&|s| s.stats_window_secs.to_string()) {
                stats.set_window_secs(new.stats_window_secs);
            }
        }
        self.refresh_ms.store(new.refresh_ms, Ordering::Relaxed);
        if changed(&|s| format!("{:?}", s.target)) {
            self.target = None;
            self.target_state = None;
            self.last_target_search = None;
        }
        if let Some(platform) = &mut self.platform {
            platform.set_frame_metric(new.frame_metric);
            platform.sync_menu(&new);
            if changed(&|s| {
                format!(
                    "{}|{}|{}",
                    s.hotkeys_enabled, s.hotkey_toggle_overlay, s.hotkey_toggle_click_through
                )
            }) {
                self.hotkey_error = platform.set_hotkeys(&new).err();
            }
        }
        if old.is_some() {
            self.dirty_since = Some(Instant::now());
        }
        self.applied = Some(new);
    }

    fn save_if_due(&mut self, force: bool) {
        if let Some(since) = self.dirty_since
            && (force || since.elapsed() >= SAVE_AFTER)
        {
            self.dirty_since = None;
            if let Err(error) = store::save(&self.settings) {
                eprintln!("cannot save the settings: {error}");
            }
        }
    }

    /// Finds the window whose frame rate is shown, and where it is.
    fn track_target(&mut self) {
        let Some(platform) = &mut self.platform else {
            return;
        };
        let previous = self.target.as_ref().map(|t| (t.hwnd, t.pid));
        match &self.settings.target {
            TargetMode::Foreground => {
                // Our own windows and the desktop leave the last game as the target.
                if let Some(window) = platform.foreground() {
                    self.target = Some(window);
                }
            }
            TargetMode::Process { exe } => {
                let still_valid = self
                    .target
                    .as_ref()
                    .is_some_and(|t| t.exe.eq_ignore_ascii_case(exe))
                    && self.target_state.is_some();
                let due = self
                    .last_target_search
                    .is_none_or(|at| at.elapsed() >= Duration::from_secs(1));
                if !still_valid && due {
                    self.last_target_search = Some(Instant::now());
                    self.target = platform.find_exe(exe);
                }
            }
        }
        self.target_state = self
            .target
            .as_ref()
            .and_then(|t| platform.window_state(t.hwnd));
        if self.target_state.is_none() && matches!(self.settings.target, TargetMode::Foreground) {
            // The window closed.
            self.target = None;
        }
        if previous != self.target.as_ref().map(|t| (t.hwnd, t.pid)) {
            platform.watch_target(self.target.as_ref());
            self.last_snapshot = None;
        }
    }

    fn refresh_readout(&mut self) {
        let interval =
            Duration::from_millis(u64::from(self.settings.refresh_ms.saturating_sub(20)));
        if self.last_snapshot.is_some_and(|at| at.elapsed() < interval) {
            return;
        }
        self.last_snapshot = Some(Instant::now());
        let now = now_ms();
        let Ok(mut stats) = self.stats.lock() else {
            return;
        };
        if self
            .last_prune
            .is_none_or(|at| at.elapsed() >= Duration::from_secs(5))
        {
            self.last_prune = Some(Instant::now());
            stats.prune(now, FORGET_MS);
        }
        let snapshot = self
            .target
            .as_ref()
            .and_then(|t| stats.snapshot(t.pid, now, self.settings.low_method, STALE_MS));
        self.target_active = snapshot.is_some();
        self.readout = snapshot.into();
    }

    /// Whether the overlay draws anything now.
    fn overlay_should_show(&self, settings_open: bool) -> bool {
        let s = &self.settings;
        let Some(state) = self.target_state else {
            return false;
        };
        if !s.overlay_visible || state.minimized {
            return false;
        }
        // While the settings are in front, the overlay stays as a live preview.
        let previewing = settings_open
            && self
                .platform
                .as_ref()
                .is_some_and(Platform::own_window_is_foreground);
        if previewing {
            return true;
        }
        let in_front = !s.only_when_foreground || state.foreground;
        // Following the foreground window, programs that draw no frames get no overlay.
        let has_frames = matches!(s.target, TargetMode::Process { .. }) || self.target_active;
        in_front && has_frames
    }

    fn manage_overlay(&mut self, app: &mut AppControl<'_>) {
        let open = app.windows().contains(&overlay::window());
        if self.settings.overlay_visible && !open {
            self.placement = OverlayPlacement::default();
            let position = overlay::initial_position(self);
            self.placement.last_set = position;
            app.open_window(
                overlay::window(),
                overlay::options(&self.settings, position),
            );
        } else if !self.settings.overlay_visible && open {
            app.close_window(overlay::window());
        }
        if open && self.last_tune.is_none_or(|at| at.elapsed() >= TUNE_EVERY) {
            self.last_tune = Some(Instant::now());
            if let Some(platform) = &mut self.platform {
                platform.tune_overlay(overlay::TITLE, self.settings.always_on_top);
            }
        }
    }

    fn quit(&mut self, app: &mut AppControl<'_>) {
        self.stop_ticker.store(true, Ordering::Relaxed);
        self.save_if_due(true);
        if let Some(platform) = &mut self.platform {
            platform.shutdown();
        }
        app.quit();
    }
}

impl App for FpsApp {
    fn ui(&mut self, ui: &mut Ui<'_>) {
        if ui.window() == overlay::window() {
            overlay::frame(self, ui);
        } else {
            settings_ui::frame(self, ui);
        }
    }

    fn close_requested(&mut self, window: Window) -> bool {
        // Only the settings window closes; the overlay is hidden from the settings or the tray.
        window != overlay::window()
    }

    fn update(&mut self, app: &mut AppControl<'_>) {
        if self.platform.is_none() {
            self.start(app);
        }
        self.handle_events(app);
        if self.quitting {
            self.quit(app);
            return;
        }
        self.apply_settings();
        if let Some(platform) = &self.platform {
            self.capture_status = platform.capture_status();
        }
        if self.capture_status == CaptureStatus::NeedsAdmin && !self.told_needs_admin {
            // Without frame times the overlay stays empty: say why, once.
            self.told_needs_admin = true;
            self.ui.page = settings_ui::Page::Target;
            self.open_settings(app);
        }
        self.track_target();
        self.refresh_readout();
        let settings_open = app.windows().contains(&settings_window());
        self.overlay_shown = self.overlay_should_show(settings_open);
        self.manage_overlay(app);
        self.save_if_due(false);
        // No quit when the last window closes: the app stays in the tray.
    }
}
