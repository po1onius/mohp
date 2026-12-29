use super::*;
use gpui::{
    ClipboardItem, ElementInputHandler, EntityInputHandler, Point, ShapedLine, UTF16Selection,
    canvas, fill, point, size,
};
use mohp::config::single_line_title;
use std::ops::Range;

#[derive(Default)]
pub(super) struct TitleEdit {
    anchor: usize,
    cursor: usize,
    marked: Option<Range<usize>>,
    layout: Option<(ShapedLine, Bounds<Pixels>)>,
}

fn bytes(text: &str, range: Range<usize>) -> Range<usize> {
    let offset = |target| {
        let mut units = 0;
        for (i, ch) in text.char_indices() {
            if units >= target {
                return i;
            }
            units += ch.len_utf16();
        }
        text.len()
    };
    let start = offset(range.start);
    start..offset(range.end).max(start)
}

fn utf16(text: &str, range: Range<usize>) -> Range<usize> {
    let start = text[..range.start].encode_utf16().count();
    start..start + text[range].encode_utf16().count()
}

impl TitleEdit {
    pub(super) fn composing(&self) -> bool {
        self.marked.is_some()
    }

    fn selection(&self) -> Range<usize> {
        self.anchor.min(self.cursor)..self.anchor.max(self.cursor)
    }

    fn select(&mut self, range: Range<usize>) {
        self.anchor = range.start;
        self.cursor = range.end;
    }

    fn index_at(&self, x: Pixels) -> Option<usize> {
        let (line, bounds) = self.layout.as_ref()?;
        Some(line.closest_index_for_x(x - bounds.left()))
    }
}

impl SettingsView {
    pub(super) fn select_title(&mut self, window: &Window) {
        self.title.marked = None;
        self.title.select(0..self.appearance.custom_title.len());
        window.notify_text_selection_changed(&self.focus);
    }

    fn edit_title(
        &mut self,
        range: Option<Range<usize>>,
        input: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Range<usize> {
        let text = &mut self.appearance.custom_title;
        let target = range
            .map(|r| bytes(text, r))
            .or(self.title.marked.take())
            .unwrap_or_else(|| self.title.selection());
        let input = single_line_title(input);
        let inserted = target.start..target.start + input.len();
        text.replace_range(target, &input);
        self.title.select(inserted.end..inserted.end);
        self.title.layout = None;
        window.notify_text_input_changed(&self.focus);
        self.preview_appearance(cx);
        inserted
    }

    pub(super) fn title_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key = &event.keystroke;
        let shortcut = key.modifiers.control || key.modifiers.platform;
        let text = &self.appearance.custom_title;
        let selected = self.title.selection();
        let cursor = self.title.cursor;
        let previous = text.floor_char_boundary(cursor.saturating_sub(1));
        let next = text.ceil_char_boundary(cursor + 1);
        match key.key.as_str() {
            "a" if shortcut => self.select_title(window),
            "v" if shortcut => {
                let item = cx.read_from_clipboard_async();
                let view = cx.weak_entity();
                window
                    .spawn(cx, async move |cx| {
                        if let Some(text) = item.await.ok().flatten().and_then(|v| v.text()) {
                            let _ = view.update_in(cx, |this, window, cx| {
                                if this.active == TITLE {
                                    this.edit_title(None, &text, window, cx);
                                }
                            });
                        }
                    })
                    .detach();
            }
            "c" | "x" if shortcut && !selected.is_empty() => {
                cx.write_to_clipboard(ClipboardItem::new_string(text[selected].to_owned()));
                if key.key == "x" {
                    self.edit_title(None, "", window, cx);
                }
            }
            "left" | "right" | "home" | "end" => {
                let extend = key.modifiers.shift;
                self.title.cursor = match key.key.as_str() {
                    "home" => 0,
                    "end" => text.len(),
                    "left" if !extend && !selected.is_empty() => selected.start,
                    "right" if !extend && !selected.is_empty() => selected.end,
                    "left" => previous,
                    _ => next,
                };
                if !extend {
                    self.title.anchor = self.title.cursor;
                }
                window.notify_text_selection_changed(&self.focus);
            }
            "backspace" | "delete" => {
                if selected.is_empty() {
                    self.title.anchor = if key.key == "backspace" {
                        previous
                    } else {
                        next
                    };
                }
                self.edit_title(None, "", window, cx);
            }
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }

    pub(super) fn title_row(&self, cx: &Context<Self>) -> impl IntoElement {
        let colors = palette(&self.appearance);
        let active = self.active == TITLE;
        let entity = cx.entity();
        let input = canvas(
            |_, _, _| (),
            move |bounds, _, window, cx| {
                if active {
                    window.handle_input(
                        &entity.read(cx).focus,
                        ElementInputHandler::new(bounds, entity.clone()),
                        cx,
                    );
                }
                entity.update(cx, |this, cx| this.paint_title(bounds, window, cx));
            },
        )
        .w_full()
        .h(px(22.));
        row()
            .w_full()
            .gap(px(8.))
            .child(
                div()
                    .w(px(160.))
                    .font_weight(FontWeight::MEDIUM)
                    .child("自定义标题"),
            )
            .child(
                row()
                    .id("custom-title")
                    .role(Role::TextInput)
                    .aria_label("自定义标题")
                    .aria_value(self.appearance.custom_title.clone())
                    .when(active, |field| field.aria_active_descendant())
                    .flex_1()
                    .min_w_0()
                    .h(px(38.))
                    .px(px(10.))
                    .bg(rgb(colors.input))
                    .border_1()
                    .border_color(rgb(if active { colors.accent } else { colors.border }))
                    .rounded(px(8.))
                    .cursor_text()
                    .child(div().w_full().overflow_hidden().child(input))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, event: &gpui::MouseDownEvent, window, cx| {
                            this.focus.focus(window, cx);
                            if this.active != TITLE {
                                this.active = TITLE;
                                this.select_title(window);
                            } else if let Some(index) = this.title.index_at(event.position.x) {
                                this.title.select(index..index);
                                window.notify_text_selection_changed(&this.focus);
                            }
                            cx.notify();
                        }),
                    ),
            )
    }

    fn paint_title(&mut self, bounds: Bounds<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let colors = palette(&self.appearance);
        let text = &self.appearance.custom_title;
        let active = self.active == TITLE;
        let placeholder = text.is_empty() && !active;
        let display = if placeholder {
            "留空则隐藏标题"
        } else {
            text.as_str()
        };
        let mut run = window.text_style().to_run(display.len());
        run.color = rgb(if placeholder {
            colors.muted
        } else {
            colors.text
        })
        .into();
        let line =
            window
                .text_system()
                .shape_line(display.to_owned().into(), px(14.), &[run], None);
        let caret = line.x_for_index(self.title.cursor);
        let scroll = if active {
            (caret + px(1.) - bounds.size.width).max(px(0.))
        } else {
            px(0.)
        };
        let origin = point(bounds.left() - scroll, bounds.top());
        let rect = |range: Range<usize>| {
            let left = origin.x + line.x_for_index(range.start);
            let right = origin.x + line.x_for_index(range.end);
            Bounds::new(
                point(left, bounds.top()),
                size((right - left).max(px(1.)), bounds.size.height),
            )
        };
        if active {
            let selection = self.title.selection();
            let color = if selection.is_empty() {
                colors.accent
            } else {
                colors.selection
            };
            window.paint_quad(fill(rect(selection), rgb(color)));
            if let Some(marked) = self.title.marked.clone() {
                let mut underline = rect(marked);
                underline.origin.y = bounds.bottom() - px(1.);
                underline.size.height = px(1.);
                window.paint_quad(fill(underline, rgb(colors.accent)));
            }
        }
        if let Err(error) = line.paint(
            origin,
            bounds.size.height,
            TextAlign::Left,
            None,
            window,
            cx,
        ) {
            tracing::warn!(错误 = %error, "无法绘制自定义标题");
        }
        self.title.layout = (!placeholder).then_some((line, Bounds::new(origin, bounds.size)));
    }
}

impl EntityInputHandler for SettingsView {
    fn text_for_range(
        &mut self,
        range: Range<usize>,
        adjusted: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        let text = &self.appearance.custom_title;
        let range = bytes(text, range);
        *adjusted = Some(utf16(text, range.clone()));
        Some(text[range].to_owned())
    }

    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        Some(UTF16Selection {
            range: utf16(&self.appearance.custom_title, self.title.selection()),
            reversed: self.title.anchor > self.title.cursor,
        })
    }

    fn set_selected_text_range(
        &mut self,
        range: Range<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.title
            .select(bytes(&self.appearance.custom_title, range));
        window.notify_text_selection_changed(&self.focus);
        cx.notify();
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        self.title
            .marked
            .clone()
            .map(|r| utf16(&self.appearance.custom_title, r))
    }

    fn unmark_text(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.title.marked = None;
        window.notify_text_input_changed(&self.focus);
        cx.notify();
    }

    fn replace_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.active == TITLE {
            self.edit_title(range, text, window, cx);
        }
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        selection: Option<Range<usize>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.active != TITLE {
            return;
        }
        let added = self.edit_title(range, text, window, cx);
        if let Some(selection) = selection {
            let selected = bytes(&self.appearance.custom_title[added.clone()], selection);
            self.title
                .select(added.start + selected.start..added.start + selected.end);
        }
        self.title.marked = (!added.is_empty()).then_some(added);
    }

    fn bounds_for_range(
        &mut self,
        range: Range<usize>,
        bounds: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let (line, layout) = self.title.layout.as_ref()?;
        let range = bytes(&self.appearance.custom_title, range);
        let x = |i| (layout.left() + line.x_for_index(i)).clamp(bounds.left(), bounds.right());
        Some(Bounds::from_corners(
            point(x(range.start), bounds.top()),
            point(x(range.end), bounds.bottom()),
        ))
    }

    fn character_index_for_point(
        &mut self,
        point: Point<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        let offset = self.title.index_at(point.x)?;
        Some(
            self.appearance.custom_title[..offset]
                .encode_utf16()
                .count(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn title_selection_handles_chinese_and_surrogate_pairs() {
        let text = "复习📖 Day 1";
        assert_eq!(&text[bytes(text, 1..4)], "习📖");
        assert_eq!(utf16(text, bytes(text, 2..4)), 2..4);
        assert_eq!(&text[bytes(text, 3..99)], " Day 1");
        assert_eq!(bytes(text, 99..100), text.len()..text.len());
    }
}
