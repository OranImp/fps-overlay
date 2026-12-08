//! The persisted settings, stored as JSON. Every field has a default, so older or partial files
//! load, and unknown fields are ignored.

use serde::{Deserialize, Serialize};

use crate::csv::FrameMetric;
use crate::stats::LowMethod;

/// Which window's frame rate is shown.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum TargetMode {
    /// Whatever window is in the foreground.
    #[default]
    Foreground,
    /// A process chosen from the list, remembered by executable name so it is found again after
    /// the game restarts.
    Process { exe: String },
}

/// How the numbers are arranged.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Layout {
    /// Side by side, labels above the values.
    #[default]
    Horizontal,
    /// One metric per row, label left and value right.
    Vertical,
    /// One line, label before each value; the smallest footprint.
    Compact,
}

/// Where the overlay sits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Anchor {
    /// A corner of the game window, followed as it moves.
    #[default]
    TargetTopLeft,
    TargetTopRight,
    TargetBottomLeft,
    TargetBottomRight,
    /// Where the user dragged it on the screen.
    Free,
}

impl Anchor {
    pub fn follows_target(self) -> bool {
        self != Anchor::Free
    }

    pub fn is_right(self) -> bool {
        matches!(self, Anchor::TargetTopRight | Anchor::TargetBottomRight)
    }

    pub fn is_bottom(self) -> bool {
        matches!(self, Anchor::TargetBottomLeft | Anchor::TargetBottomRight)
    }
}

/// The overlay's typeface (built into the program).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum OverlayFont {
    #[default]
    JetBrainsMono,
    Inter,
    Rajdhani,
    Orbitron,
}

impl OverlayFont {
    pub const ALL: [OverlayFont; 4] = [
        OverlayFont::JetBrainsMono,
        OverlayFont::Inter,
        OverlayFont::Rajdhani,
        OverlayFont::Orbitron,
    ];

    pub fn name(self) -> &'static str {
        match self {
            OverlayFont::JetBrainsMono => "JetBrains Mono",
            OverlayFont::Inter => "Inter",
            OverlayFont::Rajdhani => "Rajdhani",
            OverlayFont::Orbitron => "FO Orbital（基于 Orbitron）",
        }
    }

    /// Index of the font's stack, in the order of [`OverlayFont::ALL`].
    pub fn index(self) -> u8 {
        OverlayFont::ALL
            .iter()
            .position(|&font| font == self)
            .unwrap_or(0) as u8
    }

    /// Average advance of a digit relative to the font size, for sizing the overlay.
    pub fn digit_width(self) -> f32 {
        match self {
            OverlayFont::JetBrainsMono => 0.60,
            OverlayFont::Inter => 0.62,
            OverlayFont::Rajdhani => 0.52,
            OverlayFont::Orbitron => 0.78,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    // Target
    pub target: TargetMode,

    // Content
    pub show_fps: bool,
    pub show_low1: bool,
    pub show_frametime: bool,
    pub show_labels: bool,

    // Layout
    pub layout: Layout,
    pub anchor: Anchor,
    /// Distance from the anchored corner, in logical pixels.
    pub offset_x: i32,
    pub offset_y: i32,
    /// Top left of a free overlay, in logical screen pixels.
    pub free_position: Option<(f32, f32)>,
    pub font: OverlayFont,
    /// Size of the numbers, in logical pixels.
    pub font_size: u32,
    pub corner_radius: u32,
    pub padding: u32,

    // Appearance
    /// Opacity of the panel behind the numbers, 0–100.
    pub bg_opacity: u32,
    /// Opacity of the whole overlay, 10–100.
    pub opacity: u32,
    pub bg_color: u32,
    pub text_color: u32,
    /// Colour the numbers by how high they are.
    pub color_by_fps: bool,
    pub good_fps: u32,
    pub ok_fps: u32,

    // Behaviour
    pub overlay_visible: bool,
    pub always_on_top: bool,
    pub click_through: bool,
    /// Hide the overlay while the target is not the foreground window.
    pub only_when_foreground: bool,
    pub stats_window_secs: u32,
    pub refresh_ms: u32,
    pub low_method: LowMethod,
    pub frame_metric: FrameMetric,
    pub hotkeys_enabled: bool,
    pub hotkey_toggle_overlay: String,
    pub hotkey_toggle_click_through: String,
}

impl Default for AppSettings {
    fn default() -> AppSettings {
        AppSettings {
            target: TargetMode::Foreground,
            show_fps: true,
            show_low1: true,
            show_frametime: false,
            show_labels: true,
            layout: Layout::Horizontal,
            anchor: Anchor::TargetTopLeft,
            offset_x: 12,
            offset_y: 12,
            free_position: None,
            font: OverlayFont::JetBrainsMono,
            font_size: 22,
            corner_radius: 10,
            padding: 10,
            bg_opacity: 55,
            opacity: 100,
            bg_color: 0x0b0d12,
            text_color: 0xf5f7fa,
            color_by_fps: false,
            good_fps: 60,
            ok_fps: 30,
            overlay_visible: true,
            always_on_top: true,
            click_through: true,
            only_when_foreground: true,
            stats_window_secs: 10,
            refresh_ms: 250,
            low_method: LowMethod::AverageWorst,
            frame_metric: FrameMetric::Presents,
            hotkeys_enabled: true,
            hotkey_toggle_overlay: "Ctrl+Alt+F".into(),
            hotkey_toggle_click_through: "Ctrl+Alt+T".into(),
        }
    }
}

pub const STATS_WINDOWS: [u32; 4] = [5, 10, 30, 60];
pub const REFRESH_RATES: [u32; 3] = [250, 500, 1000];

impl AppSettings {
    /// Reads settings from JSON; anything unreadable yields the defaults.
    pub fn from_json(json: &str) -> AppSettings {
        serde_json::from_str::<AppSettings>(json)
            .map(AppSettings::sanitized)
            .unwrap_or_default()
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default()
    }

    /// Clamps every value into its valid range.
    pub fn sanitized(mut self) -> AppSettings {
        self.font_size = self.font_size.clamp(10, 72);
        self.corner_radius = self.corner_radius.min(32);
        self.padding = self.padding.min(32);
        self.bg_opacity = self.bg_opacity.min(100);
        self.opacity = self.opacity.clamp(10, 100);
        self.bg_color &= 0xff_ffff;
        self.text_color &= 0xff_ffff;
        self.offset_x = self.offset_x.clamp(-4000, 4000);
        self.offset_y = self.offset_y.clamp(-4000, 4000);
        self.ok_fps = self.ok_fps.min(1000);
        self.good_fps = self.good_fps.clamp(self.ok_fps, 1000);
        if !STATS_WINDOWS.contains(&self.stats_window_secs) {
            self.stats_window_secs = 10;
        }
        if !REFRESH_RATES.contains(&self.refresh_ms) {
            self.refresh_ms = 250;
        }
        if !(self.show_fps || self.show_low1 || self.show_frametime) {
            self.show_fps = true;
        }
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        let settings = AppSettings {
            target: TargetMode::Process {
                exe: "game.exe".into(),
            },
            layout: Layout::Vertical,
            free_position: Some((10.0, 20.0)),
            low_method: LowMethod::Percentile,
            ..AppSettings::default()
        };
        assert_eq!(AppSettings::from_json(&settings.to_json()), settings);
    }

    #[test]
    fn partial_and_broken_files() {
        let settings = AppSettings::from_json(r#"{"font_size": 30, "unknown": 1}"#);
        assert_eq!(settings.font_size, 30);
        assert_eq!(settings.refresh_ms, 250);
        assert_eq!(AppSettings::from_json("not json"), AppSettings::default());
    }

    #[test]
    fn values_are_clamped() {
        let settings = AppSettings::from_json(
            r#"{"font_size": 500, "opacity": 0, "refresh_ms": 7, "show_fps": false, "show_low1": false, "good_fps": 10, "ok_fps": 30}"#,
        );
        assert_eq!(settings.font_size, 72);
        assert_eq!(settings.opacity, 10);
        assert_eq!(settings.refresh_ms, 250);
        assert!(settings.show_fps);
        assert_eq!(settings.good_fps, 30);
    }

    #[test]
    fn font_indices_are_stable() {
        for (index, font) in OverlayFont::ALL.iter().enumerate() {
            assert_eq!(usize::from(font.index()), index);
        }
    }
}
