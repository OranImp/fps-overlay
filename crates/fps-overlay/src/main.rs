//! FPS Overlay: shows the frame rate and 1% low of the game in front, in a small always-on-top,
//! click-through overlay. Lives in the notification area; the settings window opens from there.

#![cfg_attr(windows, windows_subsystem = "windows")]

mod app;
mod fonts;
mod overlay;
mod platform;
mod settings_ui;
mod store;

pub const APP_NAME: &str = "FPS Overlay";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

fn main() {
    // A second launch only asks the running copy to show its settings.
    let Some(_instance) = platform::single_instance() else {
        return;
    };
    // Frame capture needs administrator rights (UAC prompt); declined, the program runs on and
    // the settings say what is missing.
    if platform::elevate_at_start() {
        return;
    }
    let (settings, first_run) = store::load();
    let result =
        cpui::run_in_background(app::shared_options(), app::FpsApp::new(settings, first_run));
    if let Err(error) = result {
        platform::fatal(&format!("{APP_NAME} 无法启动：{error}"));
    }
}
