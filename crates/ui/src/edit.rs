use super::*;
use std::ops::Range;
use unicode_segmentation::UnicodeSegmentation;

pub enum Edit<'a> {
    Insert(&'a str),
    Preedit(&'a str, Option<usize>),
    Backspace,
    Delete,
    Left,
    Right,
    Home,
    End,
    SelectAll,
    Cancel,
}

#[derive(Default, Clone, PartialEq)]
pub(super) struct Editor {
    anchor: usize,
    caret: usize,
    composition: String,
    ime_cursor: Option<usize>,
}

fn boundary(s: &str, i: usize) -> usize {
    s.grapheme_indices(true)
        .map(|(offset, _)| offset)
        .find(|&offset| offset >= i)
        .unwrap_or(s.len())
}
/// Text area of a field in physical pixels.
fn interior(r: Rect, scale: f32) -> Rect {
    let (x, y) = ((8. * scale).min(r.w * 0.1), 4. * scale);
    Rect::new(r.x + x, r.y + y, r.w - 2. * x, r.h - 2. * y)
}
pub(super) fn valid(s: &str) -> bool {
    s.len() <= 512
        && !s
            .chars()
            .any(|c| c.is_control() || matches!(c, '\u{2028}' | '\u{2029}'))
}

impl Editor {
    pub(super) fn end(len: usize) -> Self {
        Self {
            anchor: len,
            caret: len,
            ..Default::default()
        }
    }
    fn selection(&self) -> Range<usize> {
        self.anchor.min(self.caret)..self.anchor.max(self.caret)
    }
    pub(super) fn cancel(&mut self) {
        self.composition.clear();
        self.ime_cursor = None;
    }
    fn display(&self, value: &str) -> (String, usize, Range<usize>) {
        let mut line = value.to_owned();
        let selection = self.selection();
        if self.composition.is_empty() {
            return (line, self.caret, selection);
        }
        let start = selection.start;
        line.replace_range(selection, &self.composition);
        (
            line,
            start + self.ime_cursor.unwrap_or(self.composition.len()),
            start..start + self.composition.len(),
        )
    }
}

impl Ui {
    pub fn text_input(&mut self, value: &str) -> Option<Id> {
        if !valid(value) {
            return None;
        }
        let slot = self.insert(value.to_owned(), 18., Align::Start);
        self.controls.content_mut(slot).editor = Some(Editor::end(value.len()));
        self.controls.node_mut(slot).target = true;
        Some(self.id(slot))
    }
    /// Hint shown while the field is empty. Set an accessible name as well.
    pub fn set_placeholder(&mut self, id: Id, text: impl Into<String>) {
        if let Some(c) = self.control_mut(id) {
            c.placeholder = Some(text.into());
            self.changed(id);
        }
    }
    pub fn hovering_text(&self) -> bool {
        self.hover
            .is_some_and(|id| self.control(id).editor.is_some())
    }
    pub fn dragging_text(&self) -> bool {
        self.pressed.is_some() && self.pressed == self.editing()
    }
    pub fn editing(&self) -> Option<Id> {
        self.focus.filter(|&id| self.control(id).editor.is_some())
    }
    pub fn accepts_insertion(&self, text: &str) -> bool {
        let Some(id) = self.editing() else {
            return false;
        };
        let c = self.control(id);
        valid(text)
            && c.text.len() - c.editor.as_ref().unwrap().selection().len() + text.len() <= 512
    }
    pub fn selected_text(&self) -> Option<&str> {
        let c = self.control(self.editing()?);
        c.text.get(c.editor.as_ref()?.selection())
    }
    pub fn edit(&mut self, command: Edit<'_>, extend: bool) -> bool {
        let Some(id) = self.editing() else {
            return false;
        };
        let c = self.control(id);
        let s = &c.text;
        let old = c.editor.as_ref().unwrap();
        let mut e = old.clone();
        e.cancel();
        let mut selection = e.selection();
        let previous = || {
            s[..e.caret]
                .grapheme_indices(true)
                .next_back()
                .map_or(0, |(i, _)| i)
        };
        let next = || boundary(s, e.caret + 1);
        match command {
            Edit::Cancel => {}
            Edit::Preedit(text, cursor) => {
                if !self.accepts_insertion(text) {
                    return false;
                }
                text.clone_into(&mut e.composition);
                e.ime_cursor = cursor.filter(|&i| text.is_char_boundary(i));
            }
            Edit::SelectAll => {
                e.anchor = 0;
                e.caret = s.len();
            }
            Edit::Home | Edit::End | Edit::Left | Edit::Right => {
                e.caret = match command {
                    Edit::Home => 0,
                    Edit::End => s.len(),
                    Edit::Left if !extend && !selection.is_empty() => selection.start,
                    Edit::Right if !extend && !selection.is_empty() => selection.end,
                    Edit::Left => previous(),
                    _ => next(),
                };
                if !extend {
                    e.anchor = e.caret;
                }
            }
            Edit::Insert(_) | Edit::Delete | Edit::Backspace => {
                let insert = match command {
                    Edit::Insert(text) => text,
                    Edit::Backspace if selection.is_empty() => {
                        selection.start = previous();
                        ""
                    }
                    Edit::Delete if selection.is_empty() => {
                        selection.end = next();
                        ""
                    }
                    _ => "",
                };
                if !valid(insert) || s.len() - selection.len() + insert.len() > 512 {
                    return false;
                }
                let mut value = s.clone();
                let cursor = selection.start + insert.len();
                value.replace_range(selection, insert);
                e = Editor::end(boundary(&value, cursor));
                if e == *old && value == *s {
                    return false;
                }
                self.set_text(id, &value);
                self.control_mut(id).unwrap().editor = Some(e);
                self.mark(id);
                return true;
            }
        }
        if e == *old {
            return false;
        }
        self.control_mut(id).unwrap().editor = Some(e);
        self.mark(id);
        true
    }
    pub fn caret_at(&mut self, text: &mut Text, v: Viewport, x: f32, extend: bool) {
        let Some(id) = self.editing() else { return };
        let Some(slot) = self.slot(id) else { return };
        let bounds = self.controls.node(slot).rect;
        let c = self.controls.content_mut(slot);
        let e = c.editor.as_mut().unwrap();
        e.cancel();
        let r = interior(bounds.scale(v.scale()), v.scale());
        let size = (c.size * v.scale()).min(r.h / 1.4);
        let Some(layout) = text.line_geometry(&c.text, size, e.caret, e.selection(), None) else {
            return;
        };
        let scroll = (layout.caret - r.w + 2.).max(0.);
        if let Some(i) = text
            .line_geometry(
                &c.text,
                size,
                e.caret,
                e.selection(),
                Some(x * v.scale() - r.x + scroll),
            )
            .and_then(|g| g.hit)
        {
            e.caret = boundary(&c.text, i);
            if !extend {
                e.anchor = e.caret
            }
        }
        self.mark(id);
    }
    pub fn input_bounds(&self) -> Option<Rect> {
        self.clip(self.slot(self.editing()?)?)
    }

    pub(super) fn draw_editor(
        &self,
        item: &Painted,
        t: &Theme,
        text: &mut Text,
        scene: &mut Scene,
        scale: f32,
    ) {
        let c = self.controls.content(item.slot);
        let node = self.controls.node(item.slot);
        let clip = item.clip;
        let editor = c.editor.as_ref().unwrap();
        let bounds = node.rect.scale(scale);
        let focused = self.focus == Some(node.id);
        scene.fill_clipped(
            bounds,
            4. * scale,
            rgb(if focused { t.accent } else { t.secondary }),
            clip,
        );
        scene.fill_clipped(bounds.inset(scale), 3. * scale, rgb(t.surface), clip);
        let r = interior(bounds, scale);
        let Some(clip) = clip.intersect(r) else {
            return;
        };
        let size = (c.size * scale).min(r.h / 1.4);
        let (line, caret, selection) = editor.display(&c.text);
        let Some(layout) = text.line_geometry(&line, size, caret, selection, None) else {
            return;
        };
        let scroll = if focused {
            (layout.caret - r.w + 2.).max(0.)
        } else {
            0.
        };
        let x = (r.x - scroll).round();
        if focused {
            let mut tint = rgb(t.accent);
            tint[3] = 90;
            for (left, w) in layout.highlights {
                let (y, h) = if editor.composition.is_empty() {
                    (r.y, r.h)
                } else {
                    (r.y + r.h - 2., 2.)
                };
                scene.fill_clipped(Rect::new(x + left, y, w, h), 0., tint, clip);
            }
        }
        if line.is_empty()
            && let Some(hint) = &c.placeholder
        {
            let color = Paint(Ink::Foreground, 130).resolve(t);
            if let Some(image) = text.elided_label(hint, size, color, r.w) {
                let y = r.y + (r.h - image.size().1 as f32) * 0.5;
                scene.blit(r.x, y, image, clip);
            }
        }
        let mut fg = rgb(t.foreground);
        if !item.enabled {
            fg[3] = 100
        }
        if let Some(image) = text.label(&line, size, fg) {
            scene.blit(x, r.y + (r.h - image.size().1 as f32) * 0.5, image, clip);
        }
        if focused {
            scene.fill_clipped(
                Rect::new(x + layout.caret, r.y, scale.max(1.), r.h),
                0.,
                rgb(t.foreground),
                clip,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn grapheme_selection_and_preedit() {
        let mut u = Ui::default();
        let field = u.text_input("a\u{301}👩‍💻").unwrap();
        let label = u.label("", 15., Align::Start);
        let signal = u.text_signal("a\u{301}👩‍💻");
        u.bind_text(field, signal);
        u.bind_text(label, signal);
        u.set_bounds(field, Rect::new(0., 0., 220., 40.));
        u.input(Input::Focus(field));
        u.edit(Edit::Backspace, false);
        assert_eq!(u.text(label), Some("a\u{301}"));
        u.edit(Edit::Left, true);
        assert_eq!(u.selected_text(), Some("a\u{301}"));
        u.edit(Edit::Preedit("東京", Some(3)), false);
        assert_eq!(u.text(label), Some("a\u{301}"));
        let v = Viewport::new(220, 40, 1.).unwrap();
        let mut text = Text::default();
        let mut before = vec![0; 8800];
        u.scene(v, &mut text)
            .paint(&mut before, v.bounds())
            .unwrap();
        u.edit(Edit::Insert("東"), false);
        assert_eq!(u.text(label), Some("東"));
        assert!(!u.edit(Edit::Insert("\n"), false));
        assert_eq!(u.publish([(signal, "bad\n")]), None);
        let mut after = vec![0; 8800];
        u.scene(v, &mut text).paint(&mut after, v.bounds()).unwrap();
        assert_ne!(before, after);
        u.edit(Edit::Preedit("x", None), false);
        u.input(Input::Cancel);
        assert!(
            u.controls[&field]
                .editor
                .as_ref()
                .unwrap()
                .composition
                .is_empty()
        );
    }
}
