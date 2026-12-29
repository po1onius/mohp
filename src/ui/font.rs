use gpui::{App, Font, FontFallbacks, font};
use std::{
    borrow::Cow,
    process::Command,
    sync::{Arc, OnceLock},
};
use tracing::{debug, warn};

static UI_FONT: OnceLock<Font> = OnceLock::new();

pub fn get() -> Font {
    UI_FONT.get().cloned().unwrap_or_default()
}

fn system_match(pattern: &str) -> Option<(String, String)> {
    let output = Command::new("fc-match")
        .args(["-f", "%{family[0]}\n%{file}", pattern])
        .output()
        .ok()?;
    let output = String::from_utf8(output.stdout).ok()?;
    let (name, path) = output.split_once('\n')?;
    Some((name.to_owned(), path.to_owned()))
}

pub fn init(cx: &App) {
    let system = cx.text_system();
    let existing = system.all_font_names();
    let mut fonts = Vec::new();
    let mut family = None;
    let mut fallbacks = vec![];
    let mut loaded = std::collections::HashSet::new();
    for pattern in [
        "sans-serif:lang=en",
        "sans-serif:lang=en:weight=bold",
        "sans-serif:lang=zh-cn:charset=4e2d",
        "sans-serif:charset=0259",
    ] {
        let Some((name, path)) = system_match(pattern) else {
            continue;
        };
        if !existing.contains(&name)
            && loaded.insert(path.clone())
            && let Ok(bytes) = std::fs::read(path)
        {
            fonts.push(Cow::Owned(bytes));
        }
        if family.is_none() {
            family = Some(name);
        } else if family.as_ref() != Some(&name) && !fallbacks.contains(&name) {
            fallbacks.push(name);
        }
    }
    if !fonts.is_empty()
        && let Err(err) = system.add_fonts(fonts)
    {
        warn!(错误 = %err, "注册系统字体失败");
    }
    let available = system.all_font_names();
    if let Some(primary) = family
        .filter(|f| available.contains(f))
        .or_else(|| available.first().cloned())
    {
        fallbacks.retain(|f| available.contains(f));
        debug!(主字体 = %primary, 后备字体 = ?fallbacks, "已匹配界面字体");
        let mut ui = font(primary);
        ui.fallbacks = Some(FontFallbacks(Arc::new(fallbacks)));
        let _ = UI_FONT.set(ui);
    }
}
