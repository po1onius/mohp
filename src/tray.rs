use crate::event::{Event, Sender};
use anyhow::Result;
use std::sync::Arc;
use tray_icon::{
    Icon, TrayIcon, TrayIconBuilder,
    menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem},
};

pub struct Tray {
    _icon: TrayIcon,
    status: MenuItem,
    toggle: MenuItem,
}

impl Tray {
    pub fn new(tx: Sender) -> Result<Self> {
        let status = MenuItem::new("正在启动", false, None);
        let toggle = MenuItem::with_id("pause", "暂停提醒", true, None);
        let menu = Menu::with_items(&[
            &status,
            &PredefinedMenuItem::separator(),
            &MenuItem::with_id("show", "立即显示", true, None),
            &toggle,
            &MenuItem::with_id("settings", "设置…", true, None),
            &PredefinedMenuItem::separator(),
            &MenuItem::with_id("quit", "退出", true, None),
        ])?;
        let builder = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_icon(Icon::from_rgba(crate::ui::ICON_RGBA.to_vec(), 48, 48)?)
            .with_tooltip("MOHP · 单词浮窗");
        #[cfg(target_os = "linux")]
        let builder = builder.with_title("MOHP");
        let icon = builder.build()?;
        MenuEvent::set_event_handler(Some(Arc::new(move |event| {
            let message = match event.id.as_ref() {
                "show" => Event::Show,
                "pause" => Event::TogglePause,
                "settings" => Event::Settings,
                "quit" => Event::Quit,
                _ => return,
            };
            let _ = tx.try_send(message);
        })));
        Ok(Self {
            _icon: icon,
            status,
            toggle,
        })
    }

    pub fn update(&self, status: &str, paused: bool) {
        self.status.set_text(status);
        self.toggle.set_text(if paused {
            "恢复提醒"
        } else {
            "暂停提醒"
        });
    }
}
