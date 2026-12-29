use anyhow::Result;
use gpui::{
    App, Application, Bounds, DisplayId, Pixels, Size, Window, WindowBackgroundAppearance,
    WindowBounds, WindowKind, WindowOptions, point, px,
};

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "windows")]
mod windows;

#[derive(Debug, Copy, Clone)]
pub enum Desktop {
    #[cfg(target_os = "linux")]
    Wayland,
    #[cfg(target_os = "linux")]
    XWayland,
    #[cfg(not(target_os = "linux"))]
    Native,
}

impl Desktop {
    pub fn init() -> Result<(Self, Application)> {
        #[cfg(target_os = "linux")]
        return linux::init();
        #[cfg(not(target_os = "linux"))]
        Ok((Self::Native, gpui_platform::application()))
    }

    pub fn popup_options(self, cx: &App, dimensions: Size<Pixels>) -> WindowOptions {
        let (kind, id, bounds) = match self {
            #[cfg(target_os = "linux")]
            Self::Wayland => linux::wayland(cx, dimensions),
            #[cfg(target_os = "linux")]
            Self::XWayland => linux::xwayland(cx, dimensions),
            #[cfg(target_os = "windows")]
            Self::Native => positioned(cx, windows::active_display(), dimensions),
            #[cfg(target_os = "macos")]
            Self::Native => positioned(cx, macos::active_display(), dimensions),
        };
        WindowOptions {
            app_id: Some("mohp.card".into()),
            kind,
            display_id: id,
            focus: false,
            titlebar: None,
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            window_background: WindowBackgroundAppearance::Transparent,
            is_movable: false,
            is_resizable: false,
            is_minimizable: false,
            ..Default::default()
        }
    }
}

type Placement = (WindowKind, Option<DisplayId>, Bounds<Pixels>);

fn corner(area: Bounds<Pixels>, dimensions: Size<Pixels>) -> Bounds<Pixels> {
    let x = area.origin.x + (area.size.width - dimensions.width - px(22.)).max(px(0.));
    let y = area.origin.y + (area.size.height - dimensions.height - px(22.)).max(px(0.));
    Bounds::new(point(x, y), dimensions)
}

fn positioned(cx: &App, id: Option<DisplayId>, dimensions: Size<Pixels>) -> Placement {
    let display = id
        .and_then(|id| cx.find_display(id))
        .or_else(|| cx.primary_display());
    if let Some(display) = display {
        (
            WindowKind::PopUp,
            Some(display.id()),
            corner(display.visible_bounds(), dimensions),
        )
    } else {
        (
            WindowKind::PopUp,
            None,
            Bounds::centered(None, dimensions, cx),
        )
    }
}

pub fn prepare_popup(_window: &mut Window) {
    #[cfg(target_os = "windows")]
    windows::prevent_activation(_window);
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::size;

    #[test]
    fn positions_relative_to_the_work_area_on_any_monitor() {
        let bounds = Bounds::new(point(px(-1920.), px(36.)), size(px(1920.), px(1044.)));
        let placed = corner(bounds, crate::ui::Popup::dimensions());
        assert_eq!(placed.size, size(px(288.), px(202.)));
        assert_eq!(placed.origin, point(px(-310.), px(856.)));
    }
}
