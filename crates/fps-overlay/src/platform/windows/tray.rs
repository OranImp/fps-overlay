//! The notification-area icon: a left click opens the settings, a right click shows the menu.

use std::sync::Arc;
use std::sync::mpsc::Sender;

use cpui::Waker;
use fps_core::AppSettings;
use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

use crate::platform::AppEvent;

pub struct Tray {
    _icon: TrayIcon,
    show: CheckMenuItem,
    click_through: CheckMenuItem,
    topmost: CheckMenuItem,
}

fn icon() -> Result<Icon, String> {
    // The executable's icon (resource 1), drawn at the size the shell asks for.
    Icon::from_resource(1, None)
        .or_else(|_| {
            Icon::from_rgba(
                include_bytes!("../../../assets/icon-64.rgba").to_vec(),
                64,
                64,
            )
        })
        .map_err(|e| e.to_string())
}

impl Tray {
    pub fn create(
        events: Sender<AppEvent>,
        waker: Waker,
        settings: &AppSettings,
    ) -> Result<Tray, String> {
        let open = MenuItem::new("打开设置", true, None);
        let show = CheckMenuItem::new("显示悬浮窗", true, settings.overlay_visible, None);
        let click_through = CheckMenuItem::new("鼠标穿透", true, settings.click_through, None);
        let topmost = CheckMenuItem::new("始终置顶", true, settings.always_on_top, None);
        let quit = MenuItem::new("退出", true, None);
        let menu = Menu::with_items(&[
            &open,
            &PredefinedMenuItem::separator(),
            &show,
            &click_through,
            &topmost,
            &PredefinedMenuItem::separator(),
            &quit,
        ])
        .map_err(|e| e.to_string())?;

        let routes = [
            (open.id().clone(), AppEvent::OpenSettings),
            (show.id().clone(), AppEvent::ToggleOverlay),
            (click_through.id().clone(), AppEvent::ToggleClickThrough),
            (topmost.id().clone(), AppEvent::ToggleTopmost),
            (quit.id().clone(), AppEvent::Quit),
        ];
        let (menu_events, menu_waker) = (events.clone(), waker.clone());
        MenuEvent::set_event_handler(Some(Arc::new(move |event: MenuEvent| {
            if let Some((_, app_event)) = routes.iter().find(|(id, _)| *id == event.id) {
                let _ = menu_events.send(*app_event);
                menu_waker.wake();
            }
        })));
        TrayIconEvent::set_event_handler(Some(move |event: TrayIconEvent| {
            let open = matches!(
                event,
                TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                } | TrayIconEvent::DoubleClick {
                    button: MouseButton::Left,
                    ..
                }
            );
            if open {
                let _ = events.send(AppEvent::OpenSettings);
                waker.wake();
            }
        }));

        let icon = TrayIconBuilder::new()
            .with_id("fps-overlay")
            .with_tooltip(format!("{} · 右键查看菜单", crate::APP_NAME))
            .with_icon(icon()?)
            .with_menu(Box::new(menu))
            .with_menu_on_left_click(false)
            .build()
            .map_err(|e| e.to_string())?;
        Ok(Tray {
            _icon: icon,
            show,
            click_through,
            topmost,
        })
    }

    /// Puts the check marks in line with the settings (they toggle themselves when clicked).
    pub fn sync(&self, settings: &AppSettings) {
        self.show.set_checked(settings.overlay_visible);
        self.click_through.set_checked(settings.click_through);
        self.topmost.set_checked(settings.always_on_top);
    }
}
