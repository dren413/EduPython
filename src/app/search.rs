use super::*;
use std::ops::Range;

#[derive(Default)]
pub(super) struct Search {
    pub open: bool,
    focus: bool,
    query: String,
    replace: String,
    selected: Option<Range<usize>>,
    file: Option<Id>,
}

impl Search {
    pub fn start(&mut self) {
        self.open = true;
        self.focus = true;
        self.selected = None;
    }

    fn next(&mut self, text: &str, backward: bool) {
        if self.query.is_empty() {
            self.selected = None;
            return;
        }
        let matches = text.match_indices(&self.query).map(|(i, s)| i..i + s.len());
        let target = if backward {
            let start = self.selected.as_ref().map_or(text.len(), |r| r.start);
            matches.clone().filter(|r| r.start < start).last().or_else(|| matches.last())
        } else {
            let end = self.selected.as_ref().map_or(0, |r| r.end);
            matches
                .clone()
                .find(|r| r.start >= end)
                .or_else(|| matches.into_iter().next())
        };
        self.selected = target;
    }

    pub fn bar(&mut self, ui: &mut Ui, id: Id, text: &mut String) -> (bool, Option<(usize, usize)>) {
        if !self.open {
            return (false, None);
        }
        if self.file != Some(id) {
            self.file = Some(id);
            self.selected = None;
        }
        if self
            .selected
            .as_ref()
            .is_some_and(|r| text.get(r.clone()) != Some(self.query.as_str()))
        {
            self.selected = None;
        }
        let mut changed = false;
        let mut jump = false;
        ui.horizontal_wrapped(|ui| {
            let field = ui.add(
                egui::TextEdit::singleline(&mut self.query)
                    .desired_width(130.0)
                    .hint_text(crate::lang::t("Find in code")),
            );
            if std::mem::take(&mut self.focus) {
                field.request_focus();
            }
            let back = ui.button(crate::lang::t("Previous")).clicked();
            let next = ui.button(crate::lang::t("Next")).clicked()
                || (field.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)));
            if field.changed() {
                self.selected = None;
            }
            if back || next || field.changed() {
                self.next(text, back);
                jump = true;
                field.request_focus();
            }
            let count = if self.query.is_empty() {
                0
            } else {
                text.matches(&self.query).count()
            };
            ui.label(format!("{count}"));
            ui.add(
                egui::TextEdit::singleline(&mut self.replace)
                    .desired_width(110.0)
                    .hint_text(crate::lang::t("Replace with")),
            );
            if ui
                .add_enabled(self.selected.is_some(), egui::Button::new(crate::lang::t("Replace")))
                .clicked()
                && let Some(range) = self.selected.take()
            {
                let end = range.start + self.replace.len();
                text.replace_range(range, &self.replace);
                self.selected = Some(end..end);
                self.next(text, false);
                changed = true;
                jump = true;
            }
            if ui
                .add_enabled(count > 0, egui::Button::new(crate::lang::t("Replace all")))
                .clicked()
            {
                *text = text.replace(&self.query, &self.replace);
                self.selected = None;
                changed = true;
            }
            if ui.button(crate::lang::t("Close")).clicked() || ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
            {
                self.open = false;
                ui.memory_mut(|m| m.request_focus(id));
            }
        });
        let range = self
            .selected
            .as_ref()
            .filter(|_| jump)
            .map(|r| (text[..r.start].chars().count(), text[..r.end].chars().count()));
        (changed, range)
    }
}

#[test]
fn search_utf8_wraps() {
    let mut s = Search {
        query: "é".into(),
        ..Default::default()
    };
    s.next("éaé", false);
    assert_eq!(s.selected, Some(0..2));
    s.next("éaé", true);
    assert_eq!(s.selected, Some(3..5));
    s.next("éaé", false);
    assert_eq!(s.selected, Some(0..2));
}
