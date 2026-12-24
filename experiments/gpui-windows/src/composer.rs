//! Experimental native multiline input. Based on GPUI 0.3.0's Apache-2.0
//! `examples/input.rs`; deliberately scoped to the Windows feasibility spike.

use std::ops::Range;
use unicode_segmentation::UnicodeSegmentation;

use gpui::{
    App, Bounds, ClickEvent, Context, Element, ElementId, ElementInputHandler, Entity,
    EntityInputHandler, FocusHandle, Focusable, GlobalElementId, InteractiveElement, IntoElement,
    LayoutId, PaintQuad, Pixels, Point, Render, Role, ShapedLine, SharedString, Style, Styled,
    TextRun, UTF16Selection, Window, actions, div, fill, point, prelude::*, px, relative, rgb,
    rgba, size,
};

actions!(
    composer,
    [
        Backspace,
        InsertNewline,
        Paste,
        Left,
        Right,
        SelectLeft,
        SelectRight,
        SelectAll
    ]
);

fn utf8_offset(text: &str, utf16: usize) -> usize {
    let mut units = 0;
    for (index, ch) in text.char_indices() {
        if units >= utf16 || units + ch.len_utf16() > utf16 {
            return index;
        }
        units += ch.len_utf16();
    }
    text.len()
}

fn previous_boundary(text: &str, offset: usize) -> usize {
    text.grapheme_indices(true)
        .rev()
        .find_map(|(index, _)| (index < offset).then_some(index))
        .unwrap_or(0)
}

fn floor_boundary(text: &str, offset: usize) -> usize {
    if offset >= text.len() {
        return text.len();
    }
    text.grapheme_indices(true)
        .take_while(|(index, _)| *index <= offset)
        .last()
        .map_or(0, |(index, _)| index)
}

fn next_boundary(text: &str, offset: usize) -> usize {
    text.grapheme_indices(true)
        .find_map(|(index, _)| (index > offset).then_some(index))
        .unwrap_or(text.len())
}

pub struct Composer {
    focus: FocusHandle,
    text: String,
    selection: Range<usize>,
    selection_reversed: bool,
    marked: Option<Range<usize>>,
    layout: Option<LayoutSnapshot>,
}

struct LayoutSnapshot {
    text: String,
    bounds: Bounds<Pixels>,
    line_height: Pixels,
    lines: Vec<ShapedLine>,
}

fn line_column(text: &str, offset: usize) -> (usize, usize) {
    let before = &text[..offset];
    (
        before.bytes().filter(|byte| *byte == b'\n').count(),
        before.rsplit('\n').next().unwrap_or("").len(),
    )
}

impl Composer {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            focus: cx.focus_handle(),
            text: String::new(),
            selection: 0..0,
            selection_reversed: false,
            marked: None,
            layout: None,
        }
    }

    fn utf8_offset(&self, utf16: usize) -> usize {
        utf8_offset(&self.text, utf16)
    }

    fn utf16_offset(&self, utf8: usize) -> usize {
        self.text[..utf8].encode_utf16().count()
    }

    fn range_from_utf16(&self, range: Range<usize>) -> Range<usize> {
        self.utf8_offset(range.start)..self.utf8_offset(range.end)
    }

    fn range_to_utf16(&self, range: Range<usize>) -> Range<usize> {
        self.utf16_offset(range.start)..self.utf16_offset(range.end)
    }

    fn replace(
        &mut self,
        range: Range<usize>,
        value: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.text.replace_range(range.clone(), value);
        let cursor = range.start + value.len();
        self.selection = cursor..cursor;
        self.selection_reversed = false;
        self.marked = None;
        window.notify_text_input_changed(&self.focus);
        cx.notify();
    }

    fn backspace(&mut self, _: &Backspace, window: &mut Window, cx: &mut Context<Self>) {
        let range = if self.selection.is_empty() && self.selection.start > 0 {
            let previous = previous_boundary(&self.text, self.selection.start);
            previous..self.selection.start
        } else {
            self.selection.clone()
        };
        self.replace(range, "", window, cx);
    }

    fn newline(&mut self, _: &InsertNewline, window: &mut Window, cx: &mut Context<Self>) {
        self.replace(self.selection.clone(), "\n", window, cx);
    }

    fn paste(&mut self, _: &Paste, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
            self.replace(self.selection.clone(), &text, window, cx);
        }
    }

    fn caret(&self) -> usize {
        if self.selection_reversed {
            self.selection.start
        } else {
            self.selection.end
        }
    }

    fn select_to(&mut self, caret: usize, window: &Window, cx: &mut Context<Self>) {
        let anchor = if self.selection_reversed {
            self.selection.end
        } else {
            self.selection.start
        };
        self.selection = anchor.min(caret)..anchor.max(caret);
        self.selection_reversed = caret < anchor;
        window.notify_text_selection_changed(&self.focus);
        cx.notify();
    }

    fn move_to(&mut self, caret: usize, window: &Window, cx: &mut Context<Self>) {
        self.selection = caret..caret;
        self.selection_reversed = false;
        window.notify_text_selection_changed(&self.focus);
        cx.notify();
    }

    fn left(&mut self, _: &Left, window: &mut Window, cx: &mut Context<Self>) {
        let caret = if self.selection.is_empty() {
            previous_boundary(&self.text, self.caret())
        } else {
            self.selection.start
        };
        self.move_to(caret, window, cx);
    }

    fn right(&mut self, _: &Right, window: &mut Window, cx: &mut Context<Self>) {
        let caret = if self.selection.is_empty() {
            next_boundary(&self.text, self.caret())
        } else {
            self.selection.end
        };
        self.move_to(caret, window, cx);
    }

    fn select_left(&mut self, _: &SelectLeft, window: &mut Window, cx: &mut Context<Self>) {
        self.select_to(previous_boundary(&self.text, self.caret()), window, cx);
    }

    fn select_right(&mut self, _: &SelectRight, window: &mut Window, cx: &mut Context<Self>) {
        self.select_to(next_boundary(&self.text, self.caret()), window, cx);
    }

    fn select_all(&mut self, _: &SelectAll, window: &mut Window, cx: &mut Context<Self>) {
        self.selection = 0..self.text.len();
        self.selection_reversed = false;
        window.notify_text_selection_changed(&self.focus);
        cx.notify();
    }

    fn index_for_point(&self, point: Point<Pixels>) -> Option<usize> {
        let layout = self
            .layout
            .as_ref()
            .filter(|layout| layout.text == self.text)?;
        let row = (((point.y - layout.bounds.top()) / layout.line_height).floor() as usize)
            .min(layout.lines.len().saturating_sub(1));
        let line = layout.lines.get(row)?;
        let line_start = self
            .text
            .split('\n')
            .take(row)
            .map(|line| line.len() + 1)
            .sum::<usize>();
        Some(floor_boundary(
            &self.text,
            line_start + line.closest_index_for_x(point.x - layout.bounds.left()),
        ))
    }

    fn click(&mut self, event: &ClickEvent, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
        let position = match event {
            ClickEvent::Mouse(mouse) => Some(mouse.up.position),
            ClickEvent::Touch(touch) => Some(touch.position),
            ClickEvent::Keyboard(_) => None,
        };
        if let Some(index) = position.and_then(|point| self.index_for_point(point)) {
            self.move_to(index, window, cx);
        }
        window.request_virtual_keyboard();
    }
}

impl Focusable for Composer {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl EntityInputHandler for Composer {
    fn text_for_range(
        &mut self,
        range: Range<usize>,
        actual: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        let range = self.range_from_utf16(range);
        actual.replace(self.range_to_utf16(range.clone()));
        Some(self.text[range].to_owned())
    }

    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        Some(UTF16Selection {
            range: self.range_to_utf16(self.selection.clone()),
            reversed: self.selection_reversed,
        })
    }

    fn set_selected_text_range(
        &mut self,
        range: Range<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.selection = self.range_from_utf16(range);
        self.selection_reversed = false;
        window.notify_text_selection_changed(&self.focus);
        cx.notify();
    }

    fn text_length_utf16(&mut self, _: &mut Window, _: &mut Context<Self>) -> Option<usize> {
        Some(self.text.encode_utf16().count())
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        self.marked.clone().map(|range| self.range_to_utf16(range))
    }

    fn unmark_text(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.marked = None;
        window.notify_text_input_changed(&self.focus);
        cx.notify();
    }

    fn replace_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        value: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = range
            .map(|range| self.range_from_utf16(range))
            .or_else(|| self.marked.clone())
            .unwrap_or_else(|| self.selection.clone());
        self.replace(range, value, window, cx);
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        value: &str,
        selected: Option<Range<usize>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = range
            .map(|range| self.range_from_utf16(range))
            .or_else(|| self.marked.clone())
            .unwrap_or_else(|| self.selection.clone());
        let start = range.start;
        self.replace(range, value, window, cx);
        if !value.is_empty() {
            self.marked = Some(start..start + value.len());
        }
        if let Some(selected) = selected {
            let base = self.utf16_offset(start);
            let length = value.encode_utf16().count();
            self.selection = self.range_from_utf16(
                base + selected.start.min(length)..base + selected.end.min(length),
            );
            self.selection_reversed = false;
        }
        window.notify_text_selection_changed(&self.focus);
        cx.notify();
    }

    fn bounds_for_range(
        &mut self,
        range: Range<usize>,
        _: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let layout = self
            .layout
            .as_ref()
            .filter(|layout| layout.text == self.text)?;
        let range = self.range_from_utf16(range);
        let (start_row, start_column) = line_column(&self.text, range.start);
        let (end_row, end_column) = line_column(&self.text, range.end);
        if start_row != end_row {
            return None;
        }
        let line = layout.lines.get(start_row)?;
        let start = line.x_for_index(start_column);
        let end = line.x_for_index(end_column);
        Some(Bounds::from_corners(
            point(
                layout.bounds.left() + start,
                layout.bounds.top() + layout.line_height * start_row as f32,
            ),
            point(
                layout.bounds.left() + end.max(start + px(1.)),
                layout.bounds.top() + layout.line_height * (start_row + 1) as f32,
            ),
        ))
    }

    fn selection_bounds_for_range(
        &mut self,
        range: Range<usize>,
        _: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Vec<Bounds<Pixels>> {
        let Some(layout) = self
            .layout
            .as_ref()
            .filter(|layout| layout.text == self.text)
        else {
            return Vec::new();
        };
        let range = self.range_from_utf16(range);
        let mut result = Vec::new();
        let mut line_start = 0;
        for (row, line) in layout.lines.iter().enumerate() {
            let line_end = line_start + line.text.len();
            let start = range.start.max(line_start).min(line_end);
            let end = range.end.max(line_start).min(line_end);
            if start < end {
                result.push(Bounds::from_corners(
                    point(
                        layout.bounds.left() + line.x_for_index(start - line_start),
                        layout.bounds.top() + layout.line_height * row as f32,
                    ),
                    point(
                        layout.bounds.left() + line.x_for_index(end - line_start),
                        layout.bounds.top() + layout.line_height * (row + 1) as f32,
                    ),
                ));
            }
            line_start = line_end + 1;
        }
        result
    }

    fn character_index_for_point(
        &mut self,
        point: Point<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        self.index_for_point(point)
            .map(|index| self.utf16_offset(index))
    }
}

struct ComposerElement {
    composer: Entity<Composer>,
}

struct Prepaint {
    text: String,
    lines: Vec<ShapedLine>,
    selection: Vec<PaintQuad>,
    cursor: Option<PaintQuad>,
}

impl Element for ComposerElement {
    type RequestLayoutState = ();
    type PrepaintState = Prepaint;

    fn id(&self) -> Option<ElementId> {
        None
    }
    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&gpui::InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let mut style = Style::default();
        style.size.width = relative(1.).into();
        style.size.height = (window.line_height() * 3.).into();
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&gpui::InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> Prepaint {
        let composer = self.composer.read(cx);
        let style = window.text_style();
        let font_size = style.font_size.to_pixels(window.rem_size());
        let source = if composer.text.is_empty() {
            "Type a message…"
        } else {
            &composer.text
        };
        let lines = source
            .split('\n')
            .map(|line| {
                let text: SharedString = line.to_owned().into();
                let run = TextRun {
                    len: text.len(),
                    font: style.font(),
                    color: style.color,
                    background_color: None,
                    underline: None,
                    strikethrough: None,
                };
                window
                    .text_system()
                    .shape_line(text, font_size, &[run], None)
            })
            .collect::<Vec<_>>();
        let mut selection = Vec::new();
        if !composer.selection.is_empty() {
            let mut line_start = 0;
            for (row, line) in lines.iter().take(3).enumerate() {
                let line_end = line_start + line.text.len();
                let start = composer.selection.start.max(line_start).min(line_end);
                let end = composer.selection.end.max(line_start).min(line_end);
                if start < end {
                    selection.push(fill(
                        Bounds::from_corners(
                            point(
                                bounds.left() + line.x_for_index(start - line_start),
                                bounds.top() + window.line_height() * row as f32,
                            ),
                            point(
                                bounds.left() + line.x_for_index(end - line_start),
                                bounds.top() + window.line_height() * (row + 1) as f32,
                            ),
                        ),
                        rgba(0x5588ff55),
                    ));
                }
                line_start = line_end + 1;
            }
        }
        let before = &composer.text[..composer.caret()];
        let row = before.bytes().filter(|byte| *byte == b'\n').count().min(2);
        let column = before
            .rsplit('\n')
            .next()
            .unwrap_or("")
            .len()
            .min(lines[row].text.len());
        let cursor = if composer.focus.is_focused(window) && composer.selection.is_empty() {
            Some(fill(
                Bounds::new(
                    point(
                        bounds.left() + lines[row].x_for_index(column),
                        bounds.top() + window.line_height() * row as f32,
                    ),
                    size(px(2.), window.line_height()),
                ),
                rgb(0xf5f5f7),
            ))
        } else {
            None
        };
        Prepaint {
            text: composer.text.clone(),
            lines,
            selection,
            cursor,
        }
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&gpui::InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        prepaint: &mut Prepaint,
        window: &mut Window,
        cx: &mut App,
    ) {
        let focus = self.composer.read(cx).focus.clone();
        window.handle_input(
            &focus,
            ElementInputHandler::new(bounds, self.composer.clone()),
            cx,
        );
        for selected in prepaint.selection.drain(..) {
            window.paint_quad(selected);
        }
        for (index, line) in prepaint.lines.iter().take(3).enumerate() {
            line.paint(
                point(
                    bounds.left(),
                    bounds.top() + window.line_height() * index as f32,
                ),
                window.line_height(),
                gpui::TextAlign::Left,
                None,
                window,
                cx,
            )
            .unwrap();
        }
        if let Some(cursor) = prepaint.cursor.take() {
            window.paint_quad(cursor);
        }
        self.composer.update(cx, |composer, _| {
            composer.layout = Some(LayoutSnapshot {
                text: prepaint.text.clone(),
                bounds,
                line_height: window.line_height(),
                lines: prepaint.lines.iter().take(3).cloned().collect(),
            });
        });
    }
}

impl Render for Composer {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let focus = self.focus.clone();
        div()
            .id("composer")
            .focusable()
            .tab_stop(true)
            .role(Role::MultilineTextInput)
            .aria_label("Draft message")
            .aria_value(self.text.clone())
            .aria_placeholder("Type a message…")
            .key_context("ZoroComposer")
            .track_focus(&focus)
            .on_click(cx.listener(Self::click))
            .on_action(cx.listener(Self::backspace))
            .on_action(cx.listener(Self::newline))
            .on_action(cx.listener(Self::paste))
            .on_action(cx.listener(Self::left))
            .on_action(cx.listener(Self::right))
            .on_action(cx.listener(Self::select_left))
            .on_action(cx.listener(Self::select_right))
            .on_action(cx.listener(Self::select_all))
            .p_2()
            .bg(rgb(0x252b38))
            .text_color(rgb(0xf5f5f7))
            .child(ComposerElement {
                composer: cx.entity(),
            })
    }
}

#[cfg(test)]
mod tests {
    use super::{floor_boundary, line_column, next_boundary, previous_boundary, utf8_offset};

    #[test]
    fn utf16_offsets_preserve_non_ascii_boundaries() {
        let text = "a😀ñ";
        assert_eq!(utf8_offset(text, 1), 1);
        assert_eq!(utf8_offset(text, 2), 1);
        assert_eq!(utf8_offset(text, 3), 5);
        assert_eq!(utf8_offset(text, 4), 7);
    }

    #[test]
    fn arrow_boundaries_do_not_split_an_emoji() {
        let text = "a😀ñ";
        assert_eq!(previous_boundary(text, 5), 1);
        assert_eq!(next_boundary(text, 1), 5);
    }

    #[test]
    fn cursor_moves_by_grapheme_cluster() {
        let text = "e\u{301}👨‍👩‍👧‍👦x";
        let family_end = text.len() - 1;
        assert_eq!(next_boundary(text, 0), "e\u{301}".len());
        assert_eq!(previous_boundary(text, family_end), "e\u{301}".len());
        assert_eq!(next_boundary(text, "e\u{301}".len()), family_end);
        assert_eq!(floor_boundary(text, 1), 0);
        assert_eq!(floor_boundary(text, text.len()), text.len());
    }

    #[test]
    fn line_column_counts_bytes_after_newlines() {
        assert_eq!(line_column("ñ\n😀x", 2), (0, 2));
        assert_eq!(line_column("ñ\n😀x", 7), (1, 4));
    }
}
