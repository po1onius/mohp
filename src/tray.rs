use crate::event::{Event, Sender};
use anyhow::{Context, Result};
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
            .with_tooltip("MOHP · 单词浮窗");
        #[cfg(target_os = "linux")]
        let builder = builder.with_title("MOHP");
        #[cfg(not(target_os = "macos"))]
        let builder = builder.with_icon(icon()?);
        #[cfg(target_os = "macos")]
        let builder = builder.with_icon_templated(icon()?);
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

fn icon() -> Result<Icon> {
    use resvg::{
        tiny_skia::{Pixmap, Transform},
        usvg,
    };
    let logo = usvg::Tree::from_data(
        include_bytes!("../assets/book.svg"),
        &usvg::Options::default(),
    )?;
    let mut canvas = Pixmap::new(48, 48).context("无法创建托盘图标")?;
    resvg::render(&logo, Transform::from_scale(2., 2.), &mut canvas.as_mut());
    let mut pixels = canvas.take();
    if !cfg!(target_os = "macos") {
        for (i, pixel) in pixels.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let x = ((i % 48) as f32 - 23.5).abs();
            let y = ((i / 48) as f32 - 23.5).abs();
            let edge = (x - 12.).max(0.).hypot((y - 12.).max(0.));
            let t = f32::from(pixel[3]) / 255.;
            for (channel, base) in pixel.iter_mut().zip([15., 120., 106.]) {
                *channel = (base + (255. - base) * t) as u8;
            }
            pixel[3] = (255. * (12. - edge).clamp(0., 1.)) as u8;
        }
    }
    Ok(Icon::from_rgba(pixels, 48, 48)?)
}
