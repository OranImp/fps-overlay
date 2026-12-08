//! The overlay: a transparent, undecorated, always-on-top window showing the numbers on a rounded
//! panel. The window is a little larger than the panel, which sits in the corner the overlay is
//! anchored by; the rest is fully transparent, which the pointer passes through.

use cpui::{Color, Options, Style, Ui, Window};
use fps_core::AppSettings;
use fps_core::settings::Layout;

use crate::app::{FpsApp, Readout};
use crate::fonts;

pub const TITLE: &str = "FPS Overlay HUD";

/// Where a free overlay goes before it has been placed.
const DEFAULT_FREE_POSITION: (f32, f32) = (48.0, 48.0);
const GOOD: u32 = 0x4ade80;
const OK: u32 = 0xfacc15;
const BAD: u32 = 0xf87171;

pub fn window() -> Window {
    Window::named("overlay")
}

pub fn options(settings: &AppSettings, position: Option<(f32, f32)>) -> Options {
    let (w, h) = size(settings);
    let mut options = Options::new(TITLE)
        .size(w, h)
        .resizable(false)
        .decorations(false)
        .transparent(true)
        .always_on_top(settings.always_on_top)
        .click_through(settings.click_through)
        .focused(false)
        .skip_taskbar(true);
    if let Some((x, y)) = position {
        options = options.position(x, y);
    }
    options
}

struct Item {
    label: &'static str,
    value: String,
    color: Option<Color>,
}

fn items(s: &AppSettings, r: &Readout) -> Vec<Item> {
    let rate = |value: Option<f64>| -> (String, Option<Color>) {
        match value {
            Some(v) => {
                let color = s.color_by_fps.then(|| {
                    let v = v.round() as u32;
                    Color::hex(if v >= s.good_fps {
                        GOOD
                    } else if v >= s.ok_fps {
                        OK
                    } else {
                        BAD
                    })
                });
                (format!("{:.0}", v.min(9999.0)), color)
            }
            None => ("--".into(), None),
        }
    };
    let mut items = Vec::with_capacity(3);
    if s.show_fps {
        let (value, color) = rate(r.fps);
        items.push(Item {
            label: "FPS",
            value,
            color,
        });
    }
    if s.show_low1 {
        let (value, color) = rate(r.low1);
        items.push(Item {
            label: "1% LOW",
            value,
            color,
        });
    }
    if s.show_frametime {
        let value = r
            .frame_ms
            .map_or("--".into(), |ms| format!("{:.1}", ms.min(999.9)));
        items.push(Item {
            label: "MS",
            value,
            color: None,
        });
    }
    items
}

fn label_size(s: &AppSettings) -> f32 {
    (s.font_size as f32 * 0.42).max(9.0)
}

fn item_count(s: &AppSettings) -> f32 {
    (usize::from(s.show_fps) + usize::from(s.show_low1) + usize::from(s.show_frametime)).max(1)
        as f32
}

/// The window's size: generous estimates from the font metrics, since the panel hugs its content
/// and the rest of the window is transparent.
pub fn size(s: &AppSettings) -> (f32, f32) {
    let size = s.font_size as f32;
    let label = label_size(s);
    let digit = size * s.font.digit_width();
    let value_w = digit * 4.2;
    let label_w = if s.show_labels {
        label * s.font.digit_width() * 1.15 * 6.0
    } else {
        0.0
    };
    let pad = s.padding as f32;
    let gap = size * 0.8;
    let n = item_count(s);
    let (w, h) = match s.layout {
        Layout::Horizontal => (
            2.0 * pad + n * value_w.max(label_w) + (n - 1.0) * gap,
            1.4 * pad + if s.show_labels { label * 1.35 } else { 0.0 } + size * 1.3,
        ),
        Layout::Vertical => (
            2.0 * pad + label_w + gap * 0.75 + value_w,
            1.4 * pad + n * size * 1.3 + (n - 1.0) * size * 0.2,
        ),
        Layout::Compact => (
            2.0 * pad + n * (label_w * 0.85 + value_w + size * 0.3) + (n - 1.0) * gap * 0.75,
            1.4 * pad + size * 1.35,
        ),
    };
    ((w * 1.12 + 12.0).ceil(), (h * 1.12 + 10.0).ceil())
}

/// Draws the panel; also used as the preview in the settings window.
pub fn panel(ui: &mut Ui<'_>, s: &AppSettings, readout: &Readout, draggable: bool) {
    let size = s.font_size as f32;
    let label_px = label_size(s);
    let font = fonts::kind(s.font);
    let text = Color::hex(s.text_color);
    let muted = text.alpha(0.62);
    let bg = Color::hex(s.bg_color).alpha(s.bg_opacity as f32 / 100.0);
    let pad = s.padding as f32;
    let items = items(s, readout);

    let style = match s.layout {
        Layout::Vertical => Style::column().gap(size * 0.2),
        Layout::Horizontal => Style::row().gap(size * 0.8).items_start(),
        Layout::Compact => Style::row().gap(size * 0.6).items_baseline(),
    };
    let style = style
        .px(pad)
        .py(pad * 0.7)
        .bg(bg)
        .rounded(s.corner_radius as f32)
        .opacity(s.opacity as f32 / 100.0);
    let value_w = size * s.font.digit_width() * 4.0;
    let label_w = label_px * s.font.digit_width() * 1.15 * 6.0;

    let container = ui.container(style).when(draggable, |c| c.drag_window());
    container.children(|ui| {
        for item in &items {
            let color = item.color.unwrap_or(text);
            match s.layout {
                Layout::Horizontal => {
                    ui.column().gap(0).children(|ui| {
                        if s.show_labels {
                            ui.text(item.label)
                                .font(font)
                                .text_size(label_px)
                                .font_bold()
                                .text_color(muted);
                        }
                        ui.text(&item.value)
                            .font(font)
                            .text_size(size)
                            .line_height(size * 1.15)
                            .font_bold()
                            .text_color(color);
                    });
                }
                Layout::Vertical => {
                    ui.row().gap(size * 0.6).items_baseline().children(|ui| {
                        if s.show_labels {
                            ui.text(item.label)
                                .font(font)
                                .text_size(label_px)
                                .font_bold()
                                .text_color(muted)
                                .w(label_w);
                        }
                        ui.text(&item.value)
                            .font(font)
                            .text_size(size)
                            .line_height(size * 1.15)
                            .font_bold()
                            .text_color(color)
                            .w(value_w)
                            .text_align(cpui::Align::End);
                    });
                }
                Layout::Compact => {
                    ui.row().gap(size * 0.25).items_baseline().children(|ui| {
                        if s.show_labels {
                            ui.text(item.label)
                                .font(font)
                                .text_size(label_px)
                                .font_bold()
                                .text_color(muted);
                        }
                        ui.text(&item.value)
                            .font(font)
                            .text_size(size)
                            .line_height(size * 1.15)
                            .font_bold()
                            .text_color(color);
                    });
                }
            }
        }
    });
}

/// Where the overlay belongs now, in logical pixels, or `None` to leave it where it is.
fn desired_position(app: &FpsApp, scale: f32, (w, h): (f32, f32)) -> Option<(f32, f32)> {
    let s = &app.settings;
    if !s.anchor.follows_target() {
        return Some(s.free_position.unwrap_or(DEFAULT_FREE_POSITION));
    }
    let rect = app.target_state?.rect;
    let (left, top) = (rect.left as f32 / scale, rect.top as f32 / scale);
    let (right, bottom) = (rect.right as f32 / scale, rect.bottom as f32 / scale);
    let x = if s.anchor.is_right() {
        right - w - s.offset_x as f32
    } else {
        left + s.offset_x as f32
    };
    let y = if s.anchor.is_bottom() {
        bottom - h - s.offset_y as f32
    } else {
        top + s.offset_y as f32
    };
    Some((x.round(), y.round()))
}

/// The position to open the overlay at.
pub fn initial_position(app: &FpsApp) -> Option<(f32, f32)> {
    let scale = match (&app.platform, &app.target) {
        (Some(platform), Some(target)) => platform.dpi_scale(target.hwnd),
        _ => 1.0,
    };
    desired_position(app, scale, size(&app.settings))
}

/// After the user dragged the overlay to `pos`, keeps it there: as new offsets from the game
/// window's corner, or as the free position.
fn adopt_drag(app: &mut FpsApp, pos: (f32, f32), scale: f32, (w, h): (f32, f32)) {
    let anchor = app.settings.anchor;
    match (anchor.follows_target(), app.target_state) {
        (true, Some(state)) => {
            let rect = state.rect;
            let (left, top) = (rect.left as f32 / scale, rect.top as f32 / scale);
            let (right, bottom) = (rect.right as f32 / scale, rect.bottom as f32 / scale);
            let s = &mut app.settings;
            s.offset_x = (if anchor.is_right() {
                right - w - pos.0
            } else {
                pos.0 - left
            })
            .round() as i32;
            s.offset_y = (if anchor.is_bottom() {
                bottom - h - pos.1
            } else {
                pos.1 - top
            })
            .round() as i32;
        }
        (true, None) => {}
        (false, _) => app.settings.free_position = Some(pos),
    }
}

/// One frame of the overlay window.
pub fn frame(app: &mut FpsApp, ui: &mut Ui<'_>) {
    let settings = app.settings.clone();
    ui.set_click_through(settings.click_through);
    if app.placement.topmost_applied != Some(settings.always_on_top) {
        app.placement.topmost_applied = Some(settings.always_on_top);
        ui.set_always_on_top(settings.always_on_top);
    }

    let wanted = size(&settings);
    let current = ui.window_size();
    if (current.0 - wanted.0).abs() > 0.5 || (current.1 - wanted.1).abs() > 0.5 {
        ui.set_window_size(wanted.0, wanted.1);
    }

    let scale = ui.scale_factor().max(0.5);
    let position = ui.window_position();
    // A position that is not where we put it was dragged there (only possible while the overlay
    // takes the pointer).
    if let (Some(pos), Some(last)) = (position, app.placement.last_set)
        && !settings.click_through
        && app
            .placement
            .last_scale
            .is_none_or(|s| (s - scale).abs() < 0.01)
        && ((pos.0 - last.0).abs() > 2.0 || (pos.1 - last.1).abs() > 2.0)
    {
        adopt_drag(app, pos, scale, wanted);
        app.placement.last_set = Some(pos);
    }
    if let Some(target) = desired_position(app, scale, wanted) {
        let off =
            position.is_none_or(|p| (p.0 - target.0).abs() > 1.0 || (p.1 - target.1).abs() > 1.0);
        if off {
            ui.set_window_position(target.0, target.1);
            app.placement.last_set = Some(target);
            app.placement.last_scale = Some(scale);
        }
    }

    if !app.overlay_shown {
        // Fully transparent: nothing shows and the pointer passes through.
        return;
    }
    let anchor = settings.anchor;
    let root = ui.column().fill();
    let root = if anchor.is_right() {
        root.items_end()
    } else {
        root.items_start()
    };
    let root = if anchor.is_bottom() {
        root.justify_end()
    } else {
        root.justify_start()
    };
    let readout = app.readout;
    root.children(|ui| panel(ui, &settings, &readout, !settings.click_through));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_grow_with_the_font_and_items() {
        let mut s = AppSettings::default();
        let small = size(&s);
        s.font_size = 40;
        let big = size(&s);
        assert!(big.0 > small.0 && big.1 > small.1);
        s.show_frametime = true;
        assert!(size(&s).0 > big.0);
        s.layout = Layout::Vertical;
        let vertical = size(&s);
        assert!(vertical.1 > big.1);
    }

    #[test]
    fn items_follow_the_settings() {
        let mut s = AppSettings::default();
        let readout = Readout {
            fps: Some(143.6),
            low1: Some(97.2),
            frame_ms: Some(6.96),
        };
        let labels: Vec<_> = items(&s, &readout)
            .iter()
            .map(|i| (i.label, i.value.clone()))
            .collect();
        assert_eq!(
            labels,
            [("FPS", "144".to_string()), ("1% LOW", "97".to_string())]
        );
        s.show_frametime = true;
        s.show_fps = false;
        let values: Vec<_> = items(&s, &readout)
            .iter()
            .map(|i| i.value.clone())
            .collect();
        assert_eq!(values, ["97", "7.0"]);
        assert_eq!(items(&s, &Readout::default())[0].value, "--");
    }

    #[test]
    fn colors_by_threshold() {
        let s = AppSettings {
            color_by_fps: true,
            ..AppSettings::default()
        };
        let color = |fps| {
            items(
                &s,
                &Readout {
                    fps: Some(fps),
                    ..Readout::default()
                },
            )[0]
            .color
        };
        assert_eq!(color(144.0), Some(Color::hex(GOOD)));
        assert_eq!(color(45.0), Some(Color::hex(OK)));
        assert_eq!(color(20.0), Some(Color::hex(BAD)));
    }
}
