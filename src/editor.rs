//! Python code editor: highlighting, line numbers, smart indentation.

use eframe::egui::{
    self, Align, Align2, Color32, FontId, Frame, Id, Key, Margin, Modifiers, Rect, ScrollArea, Sense,
    TextBuffer, TextEdit, Ui, pos2, text::CCursor, text_selection::CCursorRange, vec2,
};

use crate::highlight::highlight;

const INDENT: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum EditKey {
    Tab,
    ShiftTab,
    Enter,
    Backspace,
    ToggleComment,
}

/// Pure text transformation for the smart-editing keys.
/// `start..end` is the selection in *chars*. Returns the new selection,
/// or `None` if the key should be handled by the default text edit.
pub fn apply_key(text: &mut String, start: usize, end: usize, key: EditKey) -> Option<(usize, usize)> {
    let mut chars: Vec<char> = text.chars().collect();
    let (start, end) = (start.min(end).min(chars.len()), start.max(end).min(chars.len()));
    let line_start = |chars: &[char], i: usize| chars[..i].iter().rposition(|&c| c == '\n').map_or(0, |p| p + 1);
    let line_end = |chars: &[char], i: usize| chars[i..].iter().position(|&c| c == '\n').map_or(chars.len(), |p| i + p);

    // Lines touched by the selection (as start indices).
    let touched = |chars: &[char]| -> Vec<usize> {
        let mut last = end;
        if end > start && end > 0 && chars[end - 1] == '\n' {
            last = end - 1;
        }
        let mut v = vec![line_start(chars, start)];
        for (i, &c) in chars.iter().enumerate().take(last).skip(start) {
            if c == '\n' {
                v.push(i + 1);
            }
        }
        v
    };

    let multi_line = chars[start..end].contains(&'\n');
    let result = match key {
        EditKey::Tab if !multi_line => {
            let col = start - line_start(&chars, start);
            let n = INDENT - col % INDENT;
            chars.splice(start..end, std::iter::repeat_n(' ', n));
            Some((start + n, start + n))
        }
        EditKey::Tab | EditKey::ShiftTab => {
            let lines = touched(&chars);
            let mut shift = 0isize;
            let first = lines[0];
            for &ls in lines.iter().rev() {
                if key == EditKey::Tab {
                    if line_end(&chars, ls) > ls {
                        chars.splice(ls..ls, std::iter::repeat_n(' ', INDENT));
                        shift += INDENT as isize;
                    }
                } else {
                    let n = chars[ls..].iter().take(INDENT).take_while(|&&c| c == ' ').count();
                    chars.drain(ls..ls + n);
                    shift -= n as isize;
                }
            }
            let new_end = (end as isize + shift).max(first as isize) as usize;
            if multi_line { Some((first, new_end)) } else {
                let s = (start as isize + shift).max(first as isize) as usize;
                Some((s, s))
            }
        }
        EditKey::Enter => {
            let ls = line_start(&chars, start);
            let before: String = chars[ls..start].iter().collect();
            let mut indent = before.chars().take_while(|&c| c == ' ').count();
            let trimmed = before.trim();
            if trimmed.ends_with(':') {
                indent += INDENT;
            } else if ["return", "pass", "break", "continue", "raise"]
                .iter()
                .any(|kw| trimmed == *kw || trimmed.starts_with(&format!("{kw} ")))
            {
                indent = indent.saturating_sub(INDENT);
            }
            let mut ins = vec!['\n'];
            ins.extend(std::iter::repeat_n(' ', indent));
            let pos = start + ins.len();
            chars.splice(start..end, ins);
            Some((pos, pos))
        }
        EditKey::Backspace => {
            if start != end || start == 0 {
                return None;
            }
            let ls = line_start(&chars, start);
            let col = start - ls;
            if col == 0 || !chars[ls..start].iter().all(|&c| c == ' ') {
                return None;
            }
            let n = (col - 1) % INDENT + 1;
            chars.drain(start - n..start);
            Some((start - n, start - n))
        }
        EditKey::ToggleComment => {
            let lines = touched(&chars);
            let non_empty: Vec<usize> = lines
                .iter()
                .copied()
                .filter(|&ls| chars[ls..line_end(&chars, ls)].iter().any(|c| !c.is_whitespace()))
                .collect();
            if non_empty.is_empty() {
                return Some((start, end));
            }
            let indent_of = |chars: &[char], ls: usize| chars[ls..].iter().take_while(|&&c| c == ' ').count();
            let all_commented = non_empty.iter().all(|&ls| chars.get(ls + indent_of(&chars, ls)) == Some(&'#'));
            let min_indent = non_empty.iter().map(|&ls| indent_of(&chars, ls)).min().unwrap_or(0);
            let mut delta = 0isize;
            let mut last_start = *lines.last().unwrap() as isize;
            for &ls in non_empty.iter().rev() {
                let previous = delta;
                if all_commented {
                    let p = ls + indent_of(&chars, ls);
                    let n = if chars.get(p + 1) == Some(&' ') { 2 } else { 1 };
                    chars.drain(p..p + n);
                    delta -= n as isize;
                } else {
                    chars.splice(ls + min_indent..ls + min_indent, ['#', ' ']);
                    delta += 2;
                }
                if ls != *lines.last().unwrap() {
                    last_start += delta - previous;
                }
            }
            let first = lines[0];
            let last_end = line_end(&chars, last_start as usize);
            if start == end {
                let p = (start as isize + delta).max(first as isize) as usize;
                Some((p, p))
            } else {
                Some((first, last_end))
            }
        }
    };
    *text = chars.into_iter().collect();
    result
}

pub struct EditorResponse {
    pub changed: bool,
    pub position: Option<(usize, usize)>,
}

pub struct EditorOptions<'a> {
    pub features: crate::config::EditorConfig,
    pub check: &'a crate::python::CheckResult,
    pub font_size: f32,
    pub dark: bool,
    /// 1-based line to mark as the error line.
    pub error_line: Option<usize>,
    /// 1-based line to jump to this frame.
    pub goto_line: Option<usize>,
    pub selection: Option<(usize, usize)>,
    pub bg: Color32,
}

fn char_index_of_line(text: &str, line: usize) -> usize {
    let mut current = 1;
    for (ci, c) in text.chars().enumerate() {
        if current >= line {
            return ci;
        }
        if c == '\n' {
            current += 1;
        }
    }
    text.chars().count()
}

fn cursor_position(text: &str, ci: usize) -> (usize, usize) {
    text.chars().take(ci).fold((1, 1), |(line, col), ch| {
        if ch == '\n' { (line + 1, 1) } else { (line, col + 1) }
    })
}

fn line_of_char(text: &str, ci: usize) -> usize {
    text.chars().take(ci).filter(|&c| c == '\n').count() + 1
}

pub fn show(ui: &mut Ui, id: Id, text: &mut String, opts: EditorOptions) -> EditorResponse {
    let mut changed = false;

    // ── Smart keys (only when the editor has keyboard focus) ──
    if ui.memory(|m| m.has_focus(id)) {
        let key = ui.input_mut(|i| {
            if i.consume_key(Modifiers::SHIFT, Key::Tab) {
                Some(EditKey::ShiftTab)
            } else if i.consume_key(Modifiers::NONE, Key::Tab) {
                Some(EditKey::Tab)
            } else if i.consume_key(Modifiers::COMMAND, Key::Slash) {
                Some(EditKey::ToggleComment)
            } else if !i.modifiers.any() && i.key_pressed(Key::Enter) {
                i.consume_key(Modifiers::NONE, Key::Enter);
                Some(EditKey::Enter)
            } else if !i.modifiers.any() && i.key_pressed(Key::Backspace) {
                Some(EditKey::Backspace)
            } else {
                None
            }
        });
        if let Some(key) = key {
            if apply_smart_key(ui, id, text, key) {
                changed = true;
                if key == EditKey::Backspace {
                    ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Backspace));
                }
            }
        }
    }
    let font = FontId::monospace(opts.font_size);
    let (row_h, char_w) = ui.fonts_mut(|f| (f.row_height(&font), f.glyph_width(&font, '0')));
    let n_lines = text.matches('\n').count() + 1;
    let digits = n_lines.to_string().len().max(2);
    let gutter_w = digits as f32 * char_w + 20.0;
    let margin_y = 6.0;
    let visible_rows = ((ui.available_height() - 2.0 * margin_y) / row_h).floor().max(1.0) as usize;
    let dark = opts.dark;
    let gutter_color = if dark { Color32::from_gray(110) } else { Color32::from_gray(150) };
    let gutter_active = if dark { Color32::from_gray(210) } else { Color32::from_gray(40) };
    let error_bg = if dark { Color32::from_rgba_unmultiplied(220, 60, 60, 60) } else { Color32::from_rgba_unmultiplied(230, 60, 60, 45) };

    if let Some((a,b)) = opts.selection {
        let mut state = TextEdit::load_state(ui.ctx(), id).unwrap_or_default();
        state.cursor.set_char_range(Some(CCursorRange::two(CCursor::new(a), CCursor::new(b))));
        state.store(ui.ctx(), id);
    } else if let Some(line) = opts.goto_line {
        let ci = char_index_of_line(text, line);
        let mut state = TextEdit::load_state(ui.ctx(), id).unwrap_or_default();
        state.cursor.set_char_range(Some(CCursorRange::one(CCursor::new(ci))));
        state.store(ui.ctx(), id);
        ui.memory_mut(|m| m.request_focus(id));
    }

    let mut position = None;
    Frame::NONE.fill(opts.bg).show(ui, |ui| {
        // Vertical scrolling only; long lines wrap instead of scrolling sideways.
        ScrollArea::vertical().id_salt(id.with("scroll")).auto_shrink(false).show(ui, |ui| {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                let height = (n_lines.max(visible_rows)) as f32 * row_h + 2.0 * margin_y;
                let (gutter, _) = ui.allocate_exact_size(vec2(gutter_w, height), Sense::hover());
                // Reserved now, filled after layout, so it is drawn *behind* the text.
                let background = ui.painter().add(egui::Shape::Noop);

                let font2 = font.clone();
                let mut layouter = move |ui: &Ui, buf: &dyn TextBuffer, wrap_width: f32| {
                    let mut job = highlight(buf.as_str(), font2.clone(), dark);
                    job.wrap.max_width = wrap_width;
                    ui.fonts_mut(|f| f.layout_job(job))
                };
                let output = TextEdit::multiline(text)
                    .id(id)
                    .font(font.clone())
                    .code_editor()
                    .frame(Frame::NONE)
                    .margin(Margin::symmetric(8, margin_y as i8))
                    .desired_width(ui.available_width().max(100.0))
                    .desired_rows(n_lines.max(visible_rows))
                    .lock_focus(true)
                    .layouter(&mut layouter)
                    .show(ui);
                if output.response.changed() {
                    changed = true;
                }

                // Without keyboard focus there is no active line, but the toolbar
                // still shows where the cursor of this file is.
                position = output.cursor_range.or(output.state.cursor.char_range())
                    .map(|r| cursor_position(text, r.primary.index.0));
                let active_line = position.filter(|_| output.cursor_range.is_some()).map(|(line, _)| line);
                let mut shapes = Vec::new();
                let issue = opts.check.error.as_ref().filter(|_| !changed);
                let warnings = if changed { &[][..] } else { opts.check.warnings.as_slice() };
                let orange = if dark { Color32::from_rgb(255,176,77) } else { Color32::from_rgb(186,86,0) };
                let mut pending = warnings.iter().peekable();
                let error_line = issue.map(|e| e.line).or(opts.error_line);
                let mut matches = output.cursor_range.map(|range| {
                    let (a,b) = (range.primary.index.0, range.secondary.index.0);
                    if (a == b && opts.features.matching_brackets) || (a != b && opts.features.highlight_occurrences) {
                        crate::highlight::matches_at(text, a, b)
                    } else { Vec::new() }
                }).unwrap_or_default().into_iter().peekable();
                let mut offset = 0;
                let mut column = 1;
                let mut underline = None;

                // Screen y-range of every logical line (a wrapped line spans several rows).
                let origin = output.galley_pos;
                let mut lines: Vec<(f32, f32)> = Vec::with_capacity(n_lines);
                let mut start_new = true;
                for row in &output.galley.rows {
                    let (top, bottom) = (origin.y + row.min_y(), origin.y + row.max_y());
                    if start_new {
                        lines.push((top, bottom));
                    } else if let Some(l) = lines.last_mut() {
                        l.1 = bottom;
                    }
                    let len = row.glyphs.len();
                    if start_new {
                        column = 1;
                        while pending.peek().is_some_and(|w| w.line < lines.len()) { pending.next(); }
                    }
                    if bottom >= ui.clip_rect().top() && top <= ui.clip_rect().bottom() {
                        let x = |i: usize| origin.x + row.pos.x + row.glyphs.get(i).map_or(row.size.x, |g| g.pos.x);
                        if start_new && opts.features.indentation_guides {
                            let mut depth = 0;
                            for (i,g) in row.glyphs.iter().enumerate() {
                                match g.chr {
                                    ' ' => depth += 1,
                                    '\t' => depth += INDENT - depth % INDENT,
                                    _ => break,
                                }
                                if depth % INDENT == 0 {
                                    let guide = x(i+1) - char_w * INDENT as f32 + 1.0;
                                    shapes.push(egui::Shape::line_segment([pos2(guide, top), pos2(guide, bottom)],
                                        egui::Stroke::new(1.0, Color32::from_rgba_unmultiplied(120,140,165,65))));
                                }
                            }
                        }
                        while let Some(m) = matches.peek() {
                            if m.start >= offset + len { break; }
                            if m.end > offset {
                                let rect = Rect::from_x_y_ranges(x(m.start.saturating_sub(offset))..=x(m.end-offset), top..=bottom);
                                shapes.push(egui::Shape::rect_filled(rect, 2.0, Color32::from_rgba_unmultiplied(45,170,215,72)));
                            }
                            if m.end > offset + len { break; }
                            matches.next();
                        }
                        if let Some(w) = pending.peek().filter(|w| w.line == lines.len() && w.column >= column) {
                            let i = w.column - column;
                            if i < len && error_line != Some(w.line) {
                                let left = x(i);
                                let right = x(len).min(left + 18.0 * char_w);
                                let y = bottom - 1.0;
                                ui.painter().line_segment([pos2(left, y), pos2(right, y)], egui::Stroke::new(1.5, orange));
                            }
                        }
                        if let Some(e) = issue.filter(|e| e.line == lines.len() && e.column >= column) {
                            let i = e.column - column;
                            if i < len || row.ends_with_newline || offset + len == output.galley.text().chars().count() {
                                let left = x(i.min(len));
                                underline = Some((left, bottom - 1.0));
                            }
                        }
                    }
                    column += len;
                    offset += len + usize::from(row.ends_with_newline);
                    start_new = row.ends_with_newline;
                }
                let line_range = |n: usize| -> (f32, f32) {
                    lines.get(n.saturating_sub(1)).copied().unwrap_or_else(|| {
                        let y = gutter.top() + margin_y + n.saturating_sub(1) as f32 * row_h;
                        (y, y + row_h)
                    })
                };

                let full_x = gutter.left()..=ui.max_rect().right();
                if let Some(l) = active_line.filter(|_| opts.features.highlight_current_line) {
                    let (top, bottom) = line_range(l);
                    let fill = Color32::from_rgba_unmultiplied(90, 150, 215, if dark { 26 } else { 18 });
                    shapes.push(egui::Shape::rect_filled(Rect::from_x_y_ranges(full_x.clone(), top..=bottom), 0.0, fill));
                }
                if let Some(l) = error_line {
                    let (top, bottom) = line_range(l);
                    let rect = Rect::from_x_y_ranges(full_x.clone(), top..=bottom);
                    shapes.push(egui::Shape::rect_filled(rect, 0.0, error_bg));
                    if let Some(e) = issue {
                        let red = if dark { Color32::from_rgb(255,125,125) } else { Color32::from_rgb(193,40,52) };
                        ui.painter().circle_filled(pos2(gutter.left()+5.0, top+row_h/2.0), 3.5, red);
                        if let Some((x,y)) = underline {
                            let points = (0..=6).map(|i| pos2(x + char_w*i as f32/6.0, y - (i%2) as f32*2.0)).collect();
                            ui.painter().add(egui::Shape::line(points, egui::Stroke::new(1.5, red)));
                        }
                        if ui.rect_contains_pointer(rect) {
                            let detail = crate::lang::python_message(&e.message);
                            let line = e.line;
                            let col = e.column;
                            let location = crate::lang::tr!("Line {line}, column {col}", "Ligne {line}, colonne {col}", "Zeile {line}, Spalte {col}");
                            egui::Tooltip::always_open(ui.ctx().clone(), ui.layer_id(), id.with("syntax"), egui::PopupAnchor::Pointer)
                                .show(|ui| {
                                    ui.strong(location);
                                    ui.label(detail.as_ref());
                                    if let Some(hint) = crate::lang::hint(&e.message) { ui.label(hint); }
                                });
                        }
                    }
                }
                ui.painter().set(background, egui::Shape::Vec(shapes));

                // Line numbers for the visible lines only.
                let clip = ui.clip_rect();
                let painter = ui.painter();
                for (i, &(top, bottom)) in lines.iter().enumerate() {
                    if bottom < clip.top() || top > clip.bottom() {
                        continue;
                    }
                    let n = i + 1;
                    let color = if error_line == Some(n) {
                        Color32::from_rgb(230, 80, 80)
                    } else if let Ok(index) = warnings.binary_search_by_key(&n, |w| w.line) {
                        let w = &warnings[index];
                        let mid = pos2(gutter.left()+5.0, top+row_h/2.0);
                        painter.add(egui::Shape::convex_polygon(vec![
                            mid+vec2(0.0,-4.5), mid+vec2(4.5,3.5), mid+vec2(-4.5,3.5)
                        ], orange, egui::Stroke::NONE));
                        if ui.rect_contains_pointer(Rect::from_x_y_ranges(full_x.clone(), top..=bottom)) {
                            egui::Tooltip::always_open(ui.ctx().clone(), ui.layer_id(), id.with("unreachable"), egui::PopupAnchor::Pointer)
                                .show(|ui| {
                                    ui.strong(crate::lang::t("Unreachable code"));
                                    ui.label(crate::lang::unreachable_hint(&w.reason));
                                });
                        }
                        orange
                    } else if active_line == Some(n) {
                        gutter_active
                    } else {
                        gutter_color
                    };
                    painter.text(pos2(gutter.right() - 8.0, top), Align2::RIGHT_TOP, n.to_string(), font.clone(), color);
                }

                if let Some(line) = opts.selection.map(|(i,_)|line_of_char(text,i)).or(opts.goto_line) {
                    let (top, bottom) = line_range(line);
                    ui.scroll_to_rect(Rect::from_x_y_ranges(gutter.x_range(), top..=bottom), Some(Align::Center));
                }
            });
        });
    });

    EditorResponse { changed, position }
}

fn apply_smart_key(ui: &Ui, id: Id, text: &mut String, key: EditKey) -> bool {
    let Some(mut state) = TextEdit::load_state(ui.ctx(), id) else { return false };
    let Some(range) = state.cursor.char_range() else { return false };
    let (a, b) = (range.primary.index.0, range.secondary.index.0);
    let mut new_text = text.clone();
    let Some((s, e)) = apply_key(&mut new_text, a.min(b), a.max(b), key) else { return false };
    *text = new_text;
    let range = if s == e {
        CCursorRange::one(CCursor::new(s))
    } else {
        CCursorRange::two(CCursor::new(s), CCursor::new(e))
    };
    state.cursor.set_char_range(Some(range));
    state.store(ui.ctx(), id);
    true
}

/// Whether the editor `id` has something to undo / redo.
pub fn can_undo_redo(ctx: &egui::Context, id: Id, text: &str) -> (bool, bool) {
    let Some(state) = TextEdit::load_state(ctx, id) else { return (false, false) };
    let current = (state.cursor.char_range().unwrap_or_default(), text.to_owned());
    let undoer = state.undoer();
    (undoer.has_undo(&current), undoer.has_redo(&current))
}

/// Undo (or redo) the last change in editor `id`, using the editor's own
/// history (the same one Ctrl+Z uses). Returns true if the text changed.
pub fn undo_redo(ctx: &egui::Context, id: Id, text: &mut String, redo: bool) -> bool {
    let Some(mut state) = TextEdit::load_state(ctx, id) else { return false };
    let current = (state.cursor.char_range().unwrap_or_default(), text.clone());
    let mut undoer = state.undoer();
    let restored = if redo { undoer.redo(&current).cloned() } else { undoer.undo(&current).cloned() };
    let Some((range, old_text)) = restored else { return false };
    *text = old_text;
    state.cursor.set_char_range(Some(range));
    state.set_undoer(undoer);
    state.store(ctx, id);
    ctx.memory_mut(|m| m.request_focus(id));
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(src: &str, sel: (usize, usize), key: EditKey) -> (String, Option<(usize, usize)>) {
        let mut s = src.to_string();
        let r = apply_key(&mut s, sel.0, sel.1, key);
        (s, r)
    }

    #[test]
    fn enter_indents() {
        let src = "def f():";
        assert_eq!(run(src, (8, 8), EditKey::Enter), ("def f():\n    ".into(), Some((13, 13))));
        let src = "    x = 1";
        assert_eq!(run(src, (9, 9), EditKey::Enter).0, "    x = 1\n    ");
        let src = "        return x";
        assert_eq!(run(src, (16, 16), EditKey::Enter).0, "        return x\n    ");
    }

    #[test]
    fn tab_and_backspace() {
        assert_eq!(run("ab", (1, 1), EditKey::Tab), ("a   b".into(), Some((4, 4))));
        assert_eq!(run("a\nb\n", (0, 3), EditKey::Tab).0, "    a\n    b\n");
        assert_eq!(run("    a\n  b", (0, 9), EditKey::ShiftTab).0, "a\nb");
        assert_eq!(run("        x", (8, 8), EditKey::Backspace), ("    x".into(), Some((4, 4))));
        assert_eq!(run("  a", (3, 3), EditKey::Backspace).1, None);
    }

    #[test]
    fn comments() {
        let (s, _) = run("    a\n    b", (0, 11), EditKey::ToggleComment);
        assert_eq!(s, "    # a\n    # b");
        let (s, _) = run(&s, (0, 15), EditKey::ToggleComment);
        assert_eq!(s, "    a\n    b");
    }
}

#[test]
fn toggle_three_short_lines_twice() {
    let mut text = "a\nb\né".to_owned();
    let (a,b)=apply_key(&mut text,0,5,EditKey::ToggleComment).unwrap();
    assert_eq!(apply_key(&mut text,a,b,EditKey::ToggleComment),Some((0,5)));
    assert_eq!(text, "a\nb\né");
}

#[test]
fn position_counts_characters_and_logical_lines() {
    assert_eq!(cursor_position("élève\nâge", 4), (1, 5));
    assert_eq!(cursor_position("élève\nâge", 6), (2, 1));
    assert_eq!(cursor_position("élève\nâge", 9), (2, 4));
}

#[test]
fn position_stays_when_the_editor_loses_focus() {
    let ctx = egui::Context::default();
    let id = Id::unique("focus_test");
    let mut text = "a\nbc\nd".to_owned();
    let mut frame = |goto_line| {
        let mut position = None;
        ctx.run_ui(egui::RawInput::default(), |ui| {
            position = show(ui, id, &mut text, EditorOptions {
                features: Default::default(), check: &Default::default(), font_size: 14.0, dark: false,
                error_line: None, goto_line, selection: None, bg: Color32::WHITE,
            }).position;
        }).textures_delta.clear();
        position
    };
    assert_eq!(frame(Some(2)), Some((2, 1)));
    ctx.memory_mut(|m| m.surrender_focus(id));
    assert_eq!(frame(None), Some((2, 1)));
    assert!(!ctx.memory(|m| m.has_focus(id)));
}
