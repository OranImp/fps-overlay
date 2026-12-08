//! System-wide shortcuts, such as Ctrl+Alt+F to show or hide the overlay.

use std::collections::HashMap;
use std::str::FromStr;
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};

use cpui::Waker;
use fps_core::AppSettings;
use global_hotkey::hotkey::HotKey;
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};

use crate::platform::AppEvent;

pub fn parse(text: &str) -> Option<HotKey> {
    let text: String = text.split('+').map(str::trim).collect::<Vec<_>>().join("+");
    HotKey::from_str(&text).ok()
}

pub struct Hotkeys {
    manager: GlobalHotKeyManager,
    registered: Vec<HotKey>,
    routes: Arc<Mutex<HashMap<u32, AppEvent>>>,
}

impl Hotkeys {
    pub fn new(events: Sender<AppEvent>, waker: Waker) -> Result<Hotkeys, String> {
        let manager = GlobalHotKeyManager::new().map_err(|e| e.to_string())?;
        let routes: Arc<Mutex<HashMap<u32, AppEvent>>> = Arc::default();
        let lookup = routes.clone();
        GlobalHotKeyEvent::set_event_handler(Some(move |event: GlobalHotKeyEvent| {
            if event.state() != HotKeyState::Pressed {
                return;
            }
            let app_event = lookup
                .lock()
                .ok()
                .and_then(|routes| routes.get(&event.id()).copied());
            if let Some(app_event) = app_event {
                let _ = events.send(app_event);
                waker.wake();
            }
        }));
        Ok(Hotkeys {
            manager,
            registered: Vec::new(),
            routes,
        })
    }

    /// Registers the shortcuts of `settings`, replacing the previous ones.
    pub fn apply(&mut self, settings: &AppSettings) -> Result<(), String> {
        let _ = self.manager.unregister_all(&self.registered);
        self.registered.clear();
        let mut routes = self.routes.lock().map_err(|_| "内部错误".to_string())?;
        routes.clear();
        if !settings.hotkeys_enabled {
            return Ok(());
        }
        let mut problems = Vec::new();
        for (text, event) in [
            (&settings.hotkey_toggle_overlay, AppEvent::ToggleOverlay),
            (
                &settings.hotkey_toggle_click_through,
                AppEvent::ToggleClickThrough,
            ),
        ] {
            let Some(hotkey) = parse(text) else {
                problems.push(format!("无法识别“{text}”"));
                continue;
            };
            match self.manager.register(hotkey) {
                Ok(()) => {
                    self.registered.push(hotkey);
                    routes.insert(hotkey.id(), event);
                }
                Err(_) => problems.push(format!("{text} 已被其他程序占用")),
            }
        }
        if problems.is_empty() {
            Ok(())
        } else {
            Err(problems.join("；"))
        }
    }
}
