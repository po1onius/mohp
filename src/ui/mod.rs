#[cfg(target_os = "linux")]
pub mod font;
mod popup;
mod settings;

pub use popup::Popup;
pub use settings::SettingsView;

use gpui::{Div, FontWeight, Hsla, Stateful, Svg, div, prelude::*, px, rgb, svg};
use mohp::config::Appearance;
use std::sync::{Arc, LazyLock};

struct Palette {
    surface: u32,
    input: u32,
    text: u32,
    muted: u32,
    accent: u32,
    accent_hover: u32,
    border: u32,
    tint: u32,
    tint_hover: u32,
    selection: u32,
    hover: u32,
    error: u32,
    familiar: u32,
    vague: u32,
    forget: u32,
}

const LIGHT: Palette = Palette {
    surface: 0xffffff,
    input: 0xffffff,
    text: 0x172f35,
    muted: 0x587176,
    accent: 0x0b7769,
    accent_hover: 0x086456,
    border: 0xdce7e6,
    tint: 0xe6f5ef,
    tint_hover: 0xd4eee7,
    selection: 0xc6e8e0,
    hover: 0xf0f4f4,
    error: 0xb43b39,
    familiar: 0xddf4eb,
    vague: 0xffefce,
    forget: 0xfde4e2,
};

const DARK: Palette = Palette {
    surface: 0x182125,
    input: 0x111a1e,
    text: 0xeff7f6,
    muted: 0xafc3c7,
    accent: 0x68dac2,
    accent_hover: 0x8ee9d5,
    border: 0x41535a,
    tint: 0x203f3d,
    tint_hover: 0x29544e,
    selection: 0x235f59,
    hover: 0x29393f,
    error: 0xff9e99,
    familiar: 0x19483f,
    vague: 0x4e3d20,
    forget: 0x562f35,
};

fn palette(appearance: &Appearance) -> &'static Palette {
    if appearance.dark_mode { &DARK } else { &LIGHT }
}

pub const ICON_RGBA: &[u8; 48 * 48 * 4] = include_bytes!(concat!(env!("OUT_DIR"), "/mohp.rgba"));
static LOGO: LazyLock<Arc<gpui::Image>> = LazyLock::new(|| {
    Arc::new(gpui::Image::from_bytes(
        gpui::ImageFormat::Png,
        include_bytes!(concat!(env!("OUT_DIR"), "/mohp.png")).to_vec(),
    ))
});

const CLOSE: &[u8] = include_bytes!("../../assets/close.svg");

fn icon(bytes: &'static [u8], side: f32, color: u32) -> Svg {
    svg()
        .data(bytes)
        .size(px(side))
        .flex_none()
        .text_color(rgb(color))
}

fn row() -> Div {
    div().flex().flex_row().items_center()
}

fn base(colors: &Palette) -> Div {
    let panel = div()
        .size_full()
        .flex()
        .flex_col()
        .text_size(px(14.))
        .line_height(px(21.))
        .text_color(rgb(colors.text));
    #[cfg(target_os = "linux")]
    let panel = panel.font(font::get());
    panel
}

fn button(id: &'static str, bg: u32, hovered: u32, fg: u32) -> Stateful<Div> {
    row()
        .id(id)
        .justify_center()
        .gap(px(6.))
        .h(px(38.))
        .rounded(px(9.))
        .font_weight(FontWeight::MEDIUM)
        .cursor_pointer()
        .bg(rgb(bg))
        .text_color(rgb(fg))
        .hover(move |s| s.bg(rgb(hovered)))
        .active(move |s| s.bg(Hsla::from(rgb(hovered)).opacity(0.78)))
}
