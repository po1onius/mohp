use super::*;
use crate::event::{Event, Sender};
use gpui::{Context, Pixels, Size, TextAlign, Window, relative, size};
use mohp::maimemo::{Card, Progress, Rating};

const SCALE: f32 = 0.8;

fn scaled(value: f32) -> Pixels {
    px(value * SCALE)
}

pub struct Popup {
    ticket: u64,
    tx: Sender,
    word: Card,
    progress: Option<Progress>,
    revealed: bool,
    hovered: bool,
    preview: bool,
    appearance: Appearance,
}

impl Popup {
    pub fn dimensions() -> Size<Pixels> {
        size(scaled(360.).round(), scaled(252.).round())
    }

    pub fn new(
        ticket: u64,
        tx: Sender,
        word: Card,
        progress: Option<Progress>,
        preview: bool,
        appearance: Appearance,
    ) -> Self {
        Self {
            ticket,
            tx,
            word,
            progress,
            revealed: false,
            hovered: false,
            preview,
            appearance,
        }
    }

    pub fn set_appearance(&mut self, value: Appearance, cx: &mut Context<Self>) {
        self.appearance = value;
        cx.notify();
    }

    fn hover(&mut self, inside: bool) {
        if self.hovered != inside {
            self.hovered = inside;
            tracing::debug!(鼠标在窗口内 = inside, "浮窗悬停状态变化");
            let _ = self.tx.try_send(Event::Hover(self.ticket, inside));
        }
    }

    fn interactive_area(area: Stateful<Div>, cx: &Context<Self>) -> Stateful<Div> {
        area.cursor_pointer()
            .on_mouse_move(cx.listener(|this, _, _, cx| {
                if !this.hovered {
                    this.hover(true);
                    cx.notify();
                }
            }))
            .on_mouse_exit(cx.listener(|this, _, _, cx| {
                this.hover(false);
                cx.notify();
            }))
    }

    fn header(&self, width: Pixels, cx: &Context<Self>) -> impl IntoElement {
        let colors = palette(&self.appearance);
        let title = self.appearance.custom_title.trim();
        let mut progress_bar = div().flex_1().min_w_0().h(scaled(4.)).rounded_full();
        if let Some(progress) = self.progress.filter(|p| p.total > 0) {
            let fraction = (progress.finished as f32 / progress.total as f32).clamp(0., 1.);
            progress_bar = progress_bar.bg(rgb(colors.border)).child(
                div()
                    .w(relative(fraction))
                    .h_full()
                    .rounded_full()
                    .bg(rgb(colors.accent)),
            );
        }
        row()
            .flex_none()
            .h(scaled(27.))
            .gap(scaled(10.))
            .when(!title.is_empty(), |header| {
                header.child(
                    div()
                        .flex_none()
                        .max_w(width * 0.5)
                        .truncate()
                        .text_size(scaled(15.))
                        .line_height(scaled(21.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(colors.accent))
                        .child(title.to_owned()),
                )
            })
            .child(progress_bar)
            .when(self.preview, |header| {
                header.child(
                    div()
                        .flex_none()
                        .text_size(scaled(13.))
                        .line_height(scaled(21.))
                        .text_color(rgb(colors.muted))
                        .child("预览"),
                )
            })
            .child(
                Self::interactive_area(row().id("dismiss").occlude(), cx)
                    .justify_center()
                    .size(scaled(26.))
                    .rounded_full()
                    .hover(move |s| s.bg(rgb(colors.hover)))
                    .child(icon(CLOSE, 16. * SCALE, colors.muted))
                    .on_click(cx.listener(|this, _, _, cx| {
                        cx.stop_propagation();
                        let _ = this.tx.try_send(Event::Dismiss(this.ticket));
                    })),
            )
    }

    fn body(&self) -> impl IntoElement {
        let colors = palette(&self.appearance);
        let len = self.word.spelling.chars().count();
        let size = match (len, self.revealed) {
            (0..=14, false) => 33.,
            (0..=18, true) => 24.,
            (15..=21, false) => 24.,
            _ => 19.,
        };
        let phonetic = match self.word.phonetic.trim() {
            "" => "暂无音标".to_string(),
            s if s.starts_with(['[', '/', '【']) => s.to_string(),
            s => format!("/{s}/"),
        };
        let mut text = div()
            .w_full()
            .flex()
            .flex_col()
            .text_align(TextAlign::Center)
            .items_center()
            .child(
                div()
                    .w_full()
                    .text_size(scaled(size))
                    .line_height(scaled(size + 8.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(self.word.spelling.clone()),
            )
            .child(
                div()
                    .w_full()
                    .text_color(rgb(colors.muted))
                    .text_size(scaled(15.))
                    .line_height(scaled(23.))
                    .mt(scaled(if self.revealed { 1. } else { 7. }))
                    .child(phonetic),
            );
        if self.revealed {
            let definition = if self.word.definition.is_empty() {
                "墨墨暂未提供释义".to_owned()
            } else {
                self.word.definition.clone()
            };
            text = text.child(
                div()
                    .w_full()
                    .mt(scaled(10.))
                    .border_t_1()
                    .border_color(rgb(colors.border))
                    .pt(scaled(9.))
                    .text_align(TextAlign::Left)
                    .text_size(scaled(15.))
                    .line_height(scaled(23.))
                    .child(definition),
            );
        }
        div()
            .id("word")
            .flex_1()
            .min_h_0()
            .w_full()
            .overflow_y_scroll()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .min_h_full()
                    .w_full()
                    .when(!self.revealed, |e| e.justify_center())
                    .child(text),
            )
    }

    fn rating_regions(&self, cx: &Context<Self>) -> impl IntoElement {
        let colors = palette(&self.appearance);
        let mut regions = row().absolute().inset_0();
        for (rating, fill) in [
            (Rating::Familiar, colors.familiar),
            (Rating::Vague, colors.vague),
            (Rating::Forget, colors.forget),
        ] {
            regions = regions.child(
                div()
                    .id(rating.label())
                    .flex_1()
                    .h_full()
                    .bg(rgb(colors.surface))
                    .when(rating == Rating::Familiar, |area| {
                        area.rounded_l(scaled(18.))
                    })
                    .when(rating == Rating::Forget, |area| area.rounded_r(scaled(18.)))
                    .when(self.hovered, |area| area.hover(move |s| s.bg(rgb(fill))))
                    .on_click(cx.listener(move |this, _, _, _| {
                        let _ = this.tx.try_send(Event::Rate(this.ticket, rating));
                    })),
            );
        }
        regions
    }
}

impl Render for Popup {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        #[cfg(not(target_os = "macos"))]
        self.hover(window.is_window_hovered());
        let colors = palette(&self.appearance);
        let content = base(colors)
            .rounded(scaled(18.))
            .border_1()
            .border_color(rgb(colors.border))
            .px(scaled(19.))
            .pt(scaled(12.))
            .pb(scaled(18.))
            .gap(scaled(10.))
            .child(self.header(window.viewport_size().width, cx))
            .child(self.body());
        Self::interactive_area(base(colors).id("card"), cx)
            .rounded(scaled(18.))
            .opacity(self.appearance.transparency.opacity())
            .overflow_hidden()
            .when_else(
                self.revealed,
                |card| card.child(self.rating_regions(cx)),
                |card| {
                    card.bg(rgb(colors.surface))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.revealed = true;
                            tracing::debug!("已展开单词释义");
                            let _ = this.tx.try_send(Event::Reveal(this.ticket));
                            cx.notify();
                        }))
                },
            )
            .child(content)
    }
}
