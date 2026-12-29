mod title;

use super::*;
use crate::event::{Event, Sender};
use gpui::{
    Bounds, Context, FocusHandle, KeyDownEvent, MouseButton, MouseUpEvent, Pixels, Role, TextAlign,
    Window, relative,
};
use mohp::{
    config::{Settings, Timing, Transparency},
    maimemo::{self, Sid},
};
use tokio::{runtime::Handle, task::AbortHandle};

const SID: usize = 0;
const INTERVAL: usize = 1;
const HIDE: usize = 2;
const TRANSPARENCY: usize = 3;
const DARK_MODE: usize = 4;
const TITLE: usize = 5;
const TAB_ORDER: &[usize] = &[SID, DARK_MODE, INTERVAL, HIDE, TRANSPARENCY, TITLE];
const THUMB_RADIUS: f32 = 8.;

enum NoticeTone {
    Neutral,
    Success,
    Error,
}

pub struct SettingsView {
    tx: Sender,
    runtime: Handle,
    focus: FocusHandle,
    fields: [String; 3],
    title: title::TitleEdit,
    appearance: Appearance,
    track: Bounds<Pixels>,
    drag_offset: Option<Pixels>,
    active: usize,
    selected: bool,
    notice: (String, NoticeTone),
    testing: Option<AbortHandle>,
    demo: bool,
}

impl Drop for SettingsView {
    fn drop(&mut self) {
        if let Some(request) = self.testing.take() {
            request.abort();
        }
    }
}

impl SettingsView {
    pub fn height(demo: bool) -> Pixels {
        px(if demo { 478. } else { 593. })
    }

    pub fn new(
        settings: &Settings,
        tx: Sender,
        runtime: Handle,
        demo: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        Self {
            tx,
            runtime,
            focus,
            fields: [
                settings
                    .sid
                    .as_ref()
                    .map_or(String::new(), |sid| sid.expose().to_string()),
                settings.timing.interval_secs.to_string(),
                settings.timing.hide_secs.to_string(),
            ],
            appearance: settings.appearance.clone(),
            title: title::TitleEdit::default(),
            track: Bounds::default(),
            drag_offset: None,
            active: if demo { INTERVAL } else { SID },
            selected: true,
            notice: if demo {
                ("演示模式，设置仅在本次运行生效".into(), NoticeTone::Neutral)
            } else {
                ("".into(), NoticeTone::Neutral)
            },
            testing: None,
            demo,
        }
    }

    pub fn error(&mut self, message: String, cx: &mut Context<Self>) {
        self.notice = (message, NoticeTone::Error);
        cx.notify();
    }

    fn parse_time(&self, index: usize) -> anyhow::Result<u32> {
        self.fields[index]
            .parse::<u32>()
            .map_err(|_| anyhow::anyhow!("请输入有效的整秒数"))
    }

    fn timing(&self) -> anyhow::Result<Timing> {
        Timing {
            interval_secs: self.parse_time(INTERVAL)?,
            hide_secs: self.parse_time(HIDE)?,
        }
        .validate()
    }

    fn settings(&self) -> anyhow::Result<Settings> {
        let sid = match self.fields[SID].as_str() {
            "" => None,
            value => Some(Sid::parse(value)?),
        };
        Ok(Settings {
            sid,
            timing: self.timing()?,
            appearance: self.appearance.clone(),
        })
    }

    fn save(&mut self, cx: &mut Context<Self>) {
        match self.settings() {
            Ok(settings) => {
                let _ = self.tx.try_send(Event::Saved(settings));
            }
            Err(err) => self.error(err.to_string(), cx),
        }
    }

    fn test(&mut self, cx: &mut Context<Self>) {
        if self.testing.is_some() {
            return;
        }
        let sid = match Sid::parse(&self.fields[SID]) {
            Ok(value) => value,
            Err(e) => return self.error(e.to_string(), cx),
        };
        self.notice = ("正在检查学习权限和今日计划…".into(), NoticeTone::Neutral);
        let pending = self
            .runtime
            .spawn(async move { maimemo::check_session(&sid).await });
        self.testing = Some(pending.abort_handle());
        let previous = self.fields[SID].clone();
        cx.spawn(async move |this, cx| {
            let result = pending.await;
            let _ = this.update(cx, |this, cx| {
                this.testing = None;
                if previous == this.fields[SID] {
                    this.notice = match result {
                        Ok(Ok(())) => (
                            "已连接墨墨，今日学习状态获取成功".into(),
                            NoticeTone::Success,
                        ),
                        Ok(Err(error)) => (error.to_string(), NoticeTone::Error),
                        Err(_) => ("验证任务已停止".into(), NoticeTone::Error),
                    };
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn paste(&mut self, index: usize, cx: &mut Context<Self>) {
        let item = cx.read_from_clipboard_async();
        cx.spawn(async move |this, cx| {
            let content = item.await.ok().flatten().and_then(|v| v.text());
            let _ = this.update(cx, |this, cx| {
                let text = content.as_deref().unwrap_or_default().trim();
                if index == SID {
                    match Sid::parse(text) {
                        Ok(sid) => this.fields[SID] = sid.expose().to_owned(),
                        Err(err) => return this.error(err.to_string(), cx),
                    }
                } else if !text.is_empty()
                    && text.len() <= 10
                    && text.bytes().all(|v| v.is_ascii_digit())
                {
                    this.fields[index] = text.into();
                } else {
                    return this.error("剪贴板中没有有效的整数".into(), cx);
                }
                this.active = index;
                this.selected = false;
                this.notice = ("".into(), NoticeTone::Neutral);
                cx.notify();
            });
        })
        .detach();
    }

    fn key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let k = &event.keystroke;
        let shortcut = k.modifiers.control || k.modifiers.platform;
        if self.active == TITLE && self.title.composing() {
            return;
        }
        match k.key.as_str() {
            "escape" => return window.remove_window(),
            "enter" => return self.save(cx),
            "tab" => {
                let order = &TAB_ORDER[usize::from(self.demo)..];
                let current = order
                    .iter()
                    .position(|&field| field == self.active)
                    .unwrap_or(0);
                let step = if k.modifiers.shift {
                    order.len() - 1
                } else {
                    1
                };
                self.active = order[(current + step) % order.len()];
                if self.active == TITLE {
                    self.select_title(window);
                }
                self.selected = true;
            }
            _ if self.active == TITLE => return self.title_key(event, window, cx),
            key if self.active == DARK_MODE => {
                if matches!(key, "space" | " ") && !shortcut {
                    self.toggle_dark_mode(cx);
                    cx.stop_propagation();
                }
                return;
            }
            key if self.active == TRANSPARENCY => {
                let percent = match key {
                    "left" | "down" => self.appearance.transparency.percent().saturating_sub(1),
                    "right" | "up" => self.appearance.transparency.percent() + 1,
                    "home" => 0,
                    "end" => Transparency::MAX,
                    _ => return,
                };
                self.set_transparency(percent, cx);
                cx.stop_propagation();
                return;
            }
            "a" if shortcut => self.selected = true,
            "v" if shortcut => return self.paste(self.active, cx),
            "delete" | "backspace" => {
                if self.selected {
                    self.fields[self.active].clear();
                } else {
                    self.fields[self.active].pop();
                }
                self.selected = false;
                self.notice.0.clear();
            }
            _ if !shortcut => {
                let text = k.key_char.as_deref().unwrap_or(&k.key);
                if text.len() != 1
                    || !text.as_bytes()[0].is_ascii_graphic()
                    || (self.active != SID && !text.as_bytes()[0].is_ascii_digit())
                {
                    return;
                }
                let field = &mut self.fields[self.active];
                if self.selected {
                    field.clear();
                }
                if field.len() < if self.active == SID { 4096 } else { 10 } {
                    field.push_str(text);
                }
                self.selected = false;
                self.notice.0.clear();
            }
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }

    fn field(&self, index: usize, cx: &Context<Self>) -> Stateful<Div> {
        let colors = palette(&self.appearance);
        let active = self.active == index;
        let value = &self.fields[index];
        let empty = value.is_empty();
        let displayed = if index == SID {
            if empty {
                "粘贴登录页提供的 SID".into()
            } else {
                "•".repeat(value.len().min(16))
            }
        } else {
            value.clone()
        };
        let mut field = row()
            .id(("field", index))
            .h(px(38.))
            .gap(px(2.))
            .px(px(10.))
            .bg(rgb(colors.input))
            .border_1()
            .rounded(px(8.))
            .cursor_text()
            .overflow_hidden()
            .border_color(rgb(if active { colors.accent } else { colors.border }))
            .child(
                div()
                    .truncate()
                    .text_color(rgb(if empty { colors.muted } else { colors.text }))
                    .when(active && self.selected && !empty, |s| {
                        s.bg(rgb(colors.selection))
                    })
                    .child(displayed),
            )
            .when(active && !self.selected && !empty, |s| {
                s.child(div().w(px(1.)).h(px(16.)).bg(rgb(colors.accent)))
            })
            .on_click(cx.listener(move |this, _, window, cx| {
                this.active = index;
                this.selected = true;
                this.focus.focus(window, cx);
                cx.notify();
            }));
        if index == SID {
            field = field.flex_1().min_w_0().when(!empty, |el| {
                el.child(div().flex_1()).child(
                    row()
                        .id("clear")
                        .justify_center()
                        .size(px(22.))
                        .rounded_full()
                        .cursor_pointer()
                        .hover(move |s| s.bg(rgb(colors.tint)))
                        .child(icon(CLOSE, 15., colors.muted))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.fields[SID].clear();
                            this.notice = ("保存后将清除本机登录信息".into(), NoticeTone::Neutral);
                            cx.notify();
                        })),
                )
            });
        } else {
            field = field.w(px(102.)).justify_center();
        }
        field
    }

    fn time_row(
        &self,
        index: usize,
        title: &'static str,
        subtitle: &'static str,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let colors = palette(&self.appearance);
        let step = |label: &'static str, increase: bool| {
            row()
                .id((label, index))
                .size(px(30.))
                .rounded(px(7.))
                .justify_center()
                .cursor_pointer()
                .hover(move |s| s.bg(rgb(colors.tint)))
                .text_color(rgb(colors.accent))
                .text_size(px(20.))
                .child(label)
                .on_click(cx.listener(move |this, _, _, cx| {
                    let initial = this.fields[index].parse::<u32>().unwrap_or(0);
                    let new = if increase {
                        initial.saturating_add(1)
                    } else {
                        initial.saturating_sub(1).max(1)
                    };
                    this.fields[index] = new.to_string();
                    this.active = index;
                    this.selected = true;
                    this.notice.0.clear();
                    cx.notify();
                }))
        };
        row()
            .w_full()
            .gap(px(4.))
            .justify_between()
            .child(
                div()
                    .flex_1()
                    .child(div().font_weight(FontWeight::MEDIUM).child(title))
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(rgb(colors.muted))
                            .child(subtitle),
                    ),
            )
            .child(step("−", false))
            .child(self.field(index, cx))
            .child(step("+", true))
            .child(
                div()
                    .w(px(14.))
                    .text_size(px(13.))
                    .text_color(rgb(colors.muted))
                    .child("秒"),
            )
    }

    fn preview_appearance(&self, cx: &mut Context<Self>) {
        let _ = self
            .tx
            .try_send(Event::PreviewAppearance(self.appearance.clone()));
        cx.notify();
    }

    fn toggle_dark_mode(&mut self, cx: &mut Context<Self>) {
        self.appearance.dark_mode = !self.appearance.dark_mode;
        tracing::debug!(深色模式 = self.appearance.dark_mode, "已切换外观预览");
        self.preview_appearance(cx);
    }

    fn dark_mode_switch(&self, cx: &Context<Self>) -> impl IntoElement {
        let colors = palette(&self.appearance);
        let enabled = self.appearance.dark_mode;
        row()
            .id("dark-mode")
            .role(Role::Switch)
            .aria_label("深色模式")
            .aria_toggled(if enabled {
                gpui::Toggled::True
            } else {
                gpui::Toggled::False
            })
            .h(px(26.))
            .gap(px(9.))
            .text_size(px(13.))
            .cursor_pointer()
            .when(self.active == DARK_MODE, |s| {
                s.text_color(rgb(colors.accent)).aria_active_descendant()
            })
            .hover(move |s| s.text_color(rgb(colors.accent)))
            .child("深色模式")
            .child(
                row()
                    .w(px(38.))
                    .h(px(21.))
                    .px(px(3.))
                    .rounded_full()
                    .bg(rgb(if enabled { colors.accent } else { colors.muted }))
                    .when(enabled, |s| s.justify_end())
                    .child(div().size(px(15.)).rounded_full().bg(rgb(colors.surface))),
            )
            .on_click(cx.listener(|this, _, window, cx| {
                this.active = DARK_MODE;
                this.focus.focus(window, cx);
                this.toggle_dark_mode(cx);
            }))
    }

    fn set_transparency(&mut self, percent: u32, cx: &mut Context<Self>) {
        if let Ok(value) = Transparency::new(percent)
            && self.appearance.transparency != value
        {
            self.appearance.transparency = value;
            self.notice.0.clear();
            self.preview_appearance(cx);
        }
    }

    fn slide_to(&mut self, x: Pixels, cx: &mut Context<Self>) {
        if let Some(offset) = self.drag_offset
            && self.track.size.width > px(0.)
        {
            let fraction = (x - offset - self.track.left()) / self.track.size.width;
            let percent = (fraction.clamp(0., 1.) * Transparency::MAX as f32).round();
            self.set_transparency(percent as u32, cx);
        }
    }

    fn finish_slide(&mut self, event: &MouseUpEvent, _: &mut Window, cx: &mut Context<Self>) {
        if self.drag_offset.is_some() {
            self.slide_to(event.position.x, cx);
            self.drag_offset = None;
            tracing::debug!(
                透明度百分比 = self.appearance.transparency.percent(),
                "已调节浮窗透明度"
            );
            cx.notify();
        }
    }

    fn transparency_row(&self, cx: &Context<Self>) -> impl IntoElement {
        let colors = palette(&self.appearance);
        let percent = self.appearance.transparency.percent();
        let fraction = percent as f32 / Transparency::MAX as f32;
        let active = self.active == TRANSPARENCY;
        let track = div()
            .relative()
            .w_full()
            .h(px(6.))
            .rounded_full()
            .bg(rgb(colors.border))
            .child(
                div()
                    .h_full()
                    .w(relative(fraction))
                    .rounded_full()
                    .bg(rgb(colors.accent)),
            )
            .child(
                div()
                    .absolute()
                    .left(relative(fraction))
                    .ml(px(-THUMB_RADIUS))
                    .top(px(3. - THUMB_RADIUS))
                    .size(px(2. * THUMB_RADIUS))
                    .rounded_full()
                    .border_2()
                    .border_color(rgb(colors.surface))
                    .shadow_sm()
                    .bg(rgb(if self.drag_offset.is_some() {
                        colors.accent_hover
                    } else {
                        colors.accent
                    })),
            );
        let slider = row()
            .on_children_prepainted(cx.processor(|this, bounds: Vec<Bounds<Pixels>>, _, _| {
                this.track = bounds[0];
            }))
            .id("transparency")
            .role(Role::Slider)
            .aria_label("浮窗透明度")
            .aria_min_numeric_value(0.)
            .aria_max_numeric_value(Transparency::MAX as f64)
            .aria_numeric_value(percent as f64)
            .aria_value(format!("{percent}%"))
            .aria_numeric_value_step(1.)
            .flex_1()
            .h(px(36.))
            .px(px(10.))
            .rounded(px(8.))
            .cursor_pointer()
            .when(active, |s| s.bg(rgb(colors.tint)).aria_active_descendant())
            .hover(move |s| s.bg(rgb(colors.tint)))
            .child(track)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, event: &gpui::MouseDownEvent, window, cx| {
                    this.active = TRANSPARENCY;
                    this.focus.focus(window, cx);
                    let thumb = this.track.left() + this.track.size.width * fraction;
                    let offset = event.position.x - thumb;
                    this.drag_offset = Some(if offset.abs() <= px(THUMB_RADIUS) {
                        offset
                    } else {
                        px(0.)
                    });
                    this.slide_to(event.position.x, cx);
                    cx.notify();
                }),
            );
        row()
            .w_full()
            .gap(px(8.))
            .child(
                div()
                    .w(px(160.))
                    .child(div().font_weight(FontWeight::MEDIUM).child("浮窗透明度"))
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(rgb(colors.muted))
                            .child(format!("0% 不透明，最高 {}%", Transparency::MAX)),
                    ),
            )
            .child(slider)
            .child(
                div()
                    .w(px(42.))
                    .text_align(TextAlign::Right)
                    .text_color(rgb(colors.accent))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(format!("{percent}%")),
            )
    }

    fn session(&self, cx: &Context<Self>) -> impl IntoElement {
        let colors = palette(&self.appearance);
        div()
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(
                row()
                    .justify_between()
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("墨墨登录 · SID"),
                    )
                    .child(
                        row()
                            .id("login")
                            .gap(px(3.))
                            .cursor_pointer()
                            .text_color(rgb(colors.accent))
                            .hover(move |s| s.text_color(rgb(colors.accent_hover)))
                            .child("浏览器登录")
                            .child(icon(
                                include_bytes!("../../assets/external.svg"),
                                15.,
                                colors.accent,
                            ))
                            .on_click(|_, _, cx| cx.open_url(maimemo::LOGIN_URL)),
                    ),
            )
            .child(
                row()
                    .gap(px(7.))
                    .child(self.field(SID, cx))
                    .child(
                        button("paste", colors.tint, colors.tint_hover, colors.accent)
                            .px(px(12.))
                            .child("粘贴")
                            .on_click(cx.listener(|this, _, _, cx| this.paste(SID, cx))),
                    )
                    .child(
                        button("test", colors.tint, colors.tint_hover, colors.accent)
                            .px(px(12.))
                            .child(if self.testing.is_some() {
                                "验证中"
                            } else {
                                "测试连接"
                            })
                            .on_click(cx.listener(|this, _, _, cx| this.test(cx))),
                    ),
            )
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(rgb(colors.muted))
                    .child("请先在墨墨 App 开启学习数据自动同步。SID 仅保存在本机。"),
            )
    }
}

impl Render for SettingsView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = palette(&self.appearance);
        let panel = base(colors)
            .max_w(px(520.))
            .max_h(Self::height(self.demo))
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key))
            .bg(rgb(colors.surface))
            .px(px(26.))
            .py(px(22.))
            .gap(px(18.))
            .child(
                row()
                    .gap(px(11.))
                    .child(
                        row()
                            .size(px(36.))
                            .justify_center()
                            .rounded(px(10.))
                            .bg(rgb(colors.accent))
                            .child(icon(BOOK, 25., colors.surface)),
                    )
                    .child(
                        div()
                            .text_size(px(20.))
                            .line_height(px(28.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("单词浮窗"),
                    )
                    .child(
                        div()
                            .flex_1()
                            .text_size(px(13.))
                            .text_color(rgb(colors.muted))
                            .child("MOHP"),
                    )
                    .child(
                        button("preview", colors.surface, colors.tint, colors.accent)
                            .px(px(8.))
                            .child("预览浮窗")
                            .on_click(cx.listener(|this, _, _, cx| match this.timing() {
                                Ok(timing) => {
                                    let _ = this
                                        .tx
                                        .try_send(Event::Preview(timing, this.appearance.clone()));
                                }
                                Err(e) => this.error(e.to_string(), cx),
                            })),
                    ),
            )
            .when(!self.demo, |el| el.child(self.session(cx)))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(14.))
                    .pt(px(17.))
                    .border_t_1()
                    .border_color(rgb(colors.border))
                    .child(
                        row()
                            .gap(px(6.))
                            .child(icon(
                                include_bytes!("../../assets/clock.svg"),
                                17.,
                                colors.accent,
                            ))
                            .child(
                                div()
                                    .flex_1()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child("提醒与外观"),
                            )
                            .child(self.dark_mode_switch(cx)),
                    )
                    .child(self.time_row(INTERVAL, "弹出间隔", "上次关闭后，多久再次弹出", cx))
                    .child(self.time_row(HIDE, "自动隐藏", "鼠标未进入或移出后开始计时", cx))
                    .child(self.transparency_row(cx))
                    .child(self.title_row(cx)),
            )
            .child(
                div()
                    .flex_1()
                    .text_size(px(13.))
                    .text_color(rgb(match self.notice.1 {
                        NoticeTone::Neutral => colors.muted,
                        NoticeTone::Success => colors.accent,
                        NoticeTone::Error => colors.error,
                    }))
                    .child(self.notice.0.clone()),
            )
            .child(
                row()
                    .flex_none()
                    .gap(px(8.))
                    .child(
                        button("exit", colors.surface, colors.hover, colors.muted)
                            .px(px(6.))
                            .child("退出程序")
                            .on_click(cx.listener(|this, _, _, _| {
                                let _ = this.tx.try_send(Event::Quit);
                            })),
                    )
                    .child(div().flex_1())
                    .child(
                        button("cancel", colors.surface, colors.hover, colors.muted)
                            .w(px(80.))
                            .child("取消")
                            .on_click(|_, window, _| window.remove_window()),
                    )
                    .child(
                        button("save", colors.accent, colors.accent_hover, colors.surface)
                            .w(px(116.))
                            .child("保存设置")
                            .on_click(cx.listener(|this, _, _, cx| this.save(cx))),
                    ),
            );
        base(colors)
            .items_center()
            .justify_center()
            .bg(rgb(colors.surface))
            .on_mouse_move(cx.listener(|this, event: &gpui::MouseMoveEvent, _, cx| {
                if this.drag_offset.is_some() {
                    if event.dragging() {
                        this.slide_to(event.position.x, cx);
                    } else {
                        this.drag_offset = None;
                        cx.notify();
                    }
                }
            }))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::finish_slide))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::finish_slide))
            .child(panel)
    }
}
