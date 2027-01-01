//! Text fields: selection, composition, history and drawing. What only fields
//! with several lines need is in `area`.
use super::{
    area::{Area, Geometry},
    *,
};
use std::{borrow::Cow, collections::VecDeque, ops::Range};
use unicode_segmentation::{GraphemeCursor, UnicodeSegmentation};

#[non_exhaustive]
pub enum Edit<'a> {
    /// Typed or pasted text. Line breaks and tabs become spaces, other control
    /// characters and one trailing line break are dropped, and text beyond the
    /// limit of the field is cut off, see [`Ui::truncated`].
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
    /// To the start of this or the previous word.
    WordLeft,
    /// To the start of the next word.
    WordRight,
    BackspaceWord,
    DeleteWord,
    Undo,
    Redo,
    /// By visual lines in a text area, keeping the column.
    Up,
    Down,
    PageUp,
    PageDown,
    /// To the start of the whole text, also with several lines.
    TextStart,
    TextEnd,
}

/// Bytes a field holds unless [`Ui::set_max_len`] changes it. The renderer
/// does not shape longer lines.
pub(super) const LIMIT: usize = 4096;
const MASK: &str = "•";

pub(super) struct Editor {
    anchor: usize,
    pub(super) caret: usize,
    pub(super) composition: String,
    ime_cursor: Option<usize>,
    /// Largest value in bytes.
    pub limit: usize,
    pub masked: bool,
    pub read_only: bool,
    /// Bytes missing from the last insertion.
    truncated: usize,
    history: History,
    grain: Grain,
    /// For several lines.
    pub(super) area: Option<Box<Area>>,
    pub(super) geometry: Option<Geometry>,
}
/// What dragging selects, set by the number of clicks before it.
#[derive(Clone, PartialEq)]
enum Grain {
    Character,
    /// The word that was double-clicked always stays selected.
    Word(Range<usize>),
    All,
}

/// Which changes can join into one step.
#[derive(Clone, Copy, PartialEq)]
enum Merge {
    Never,
    Typing,
    Backspace,
    Delete,
}
struct Change {
    at: usize,
    removed: String,
    inserted: String,
    /// Anchor and caret to return to.
    before: (usize, usize),
    merge: Merge,
}
/// Undo steps of one field. Setting the value from outside clears them.
#[derive(Default)]
struct History {
    done: VecDeque<Change>,
    undone: Vec<Change>,
    bytes: usize,
    /// The last step still accepts more changes of its kind.
    open: bool,
}
impl History {
    const STEPS: usize = 100;
    const BYTES: usize = 64 * 1024;
    /// `limit` is the size of the field, which should be undone a few times.
    fn push(&mut self, change: Change, limit: usize) {
        let budget = Self::BYTES.max(4 * limit);
        self.undone.clear();
        self.bytes += change.bytes();
        let open = std::mem::replace(&mut self.open, change.merge != Merge::Never);
        let last = self.done.back_mut().filter(|_| open);
        if !last.is_some_and(|last| last.absorb(&change)) {
            self.done.push_back(change);
        }
        while self.done.len() > Self::STEPS || self.bytes > budget {
            let Some(old) = self.done.pop_front() else {
                break;
            };
            self.bytes -= old.bytes();
        }
        if self.done.is_empty() {
            self.open = false;
        }
    }
}
impl Change {
    fn bytes(&self) -> usize {
        self.removed.len() + self.inserted.len()
    }
    /// Join a directly following change of the same kind.
    fn absorb(&mut self, next: &Change) -> bool {
        if self.merge != next.merge {
            return false;
        }
        match self.merge {
            Merge::Never => return false,
            Merge::Typing => {
                let space = |s: &str| s.ends_with(char::is_whitespace);
                // Each step is a word with the space behind it.
                if next.at != self.at + self.inserted.len()
                    || !next.removed.is_empty()
                    || space(&self.inserted) && !space(&next.inserted)
                {
                    return false;
                }
                self.inserted.push_str(&next.inserted);
            }
            Merge::Backspace => {
                if next.at + next.removed.len() != self.at {
                    return false;
                }
                self.at = next.at;
                self.removed.insert_str(0, &next.removed);
            }
            Merge::Delete => {
                if next.at != self.at {
                    return false;
                }
                self.removed.push_str(&next.removed);
            }
        }
        true
    }
}

/// Bytes in each selectable character. AccessKit has one byte for a length,
/// so graphemes beyond that are listed by code point.
pub(super) fn characters(s: &str) -> Vec<u8> {
    let mut lengths = Vec::with_capacity(s.len());
    for g in s.graphemes(true) {
        match u8::try_from(g.len()) {
            Ok(length) => lengths.push(length),
            Err(_) => lengths.extend(g.chars().map(|c| c.len_utf8() as u8)),
        }
    }
    lengths
}

/// The first start of a grapheme from `i` on, or the end.
pub(super) fn boundary(s: &str, mut i: usize) -> usize {
    if i >= s.len() {
        return s.len();
    }
    while !s.is_char_boundary(i) {
        i += 1;
    }
    let cursor = || GraphemeCursor::new(i, s.len(), true);
    if cursor().is_boundary(s, 0) == Ok(true) {
        return i;
    }
    let next = cursor().next_boundary(s, 0);
    next.ok().flatten().unwrap_or(s.len())
}
/// Around a position between two line breaks.
pub(super) fn line_start(s: &str, i: usize) -> usize {
    let found = s[..i].char_indices().rev().find(|c| line_break(c.1));
    found.map_or(0, |(at, c)| at + c.len_utf8())
}
pub(super) fn line_end(s: &str, i: usize) -> usize {
    s[i..].find(line_break).map_or(s.len(), |n| i + n)
}
/// Longest prefix of whole graphemes within `room` bytes.
fn prefix(s: &str, room: usize) -> &str {
    if s.len() <= room {
        return s;
    }
    let ends = s.grapheme_indices(true).map(|(i, g)| i + g.len());
    let end = ends.take_while(|&end| end <= room).last();
    &s[..end.unwrap_or(0)]
}
/// The word, space or punctuation around a position.
fn word_at(s: &str, i: usize) -> Range<usize> {
    let words = s.split_word_bound_indices();
    let found = words.take_while(|w| w.0 <= i).last();
    found.map_or(0..0, |(start, word)| start..start + word.len())
}
fn word_starts(s: &str) -> impl DoubleEndedIterator<Item = usize> + '_ {
    s.split_word_bound_indices()
        .filter(|(_, word)| !word.starts_with(char::is_whitespace))
        .map(|(start, _)| start)
}
pub(super) fn line_break(c: char) -> bool {
    matches!(
        c,
        '\n' | '\r' | '\u{b}' | '\u{c}' | '\u{85}' | '\u{2028}' | '\u{2029}'
    )
}
/// Values set by the application, a signal or assistive technology are taken
/// as they are or not at all, so that they never differ from their source.
fn valid(s: &str, limit: usize) -> bool {
    s.len() <= limit && !s.chars().any(|c| c.is_control() || line_break(c))
}
/// One line from arbitrary clipboard text.
fn clean(s: &str) -> Cow<'_, str> {
    if valid(s, usize::MAX) {
        return s.into();
    }
    // Copying a whole line usually includes its end.
    let s = s
        .strip_suffix("\r\n")
        .or_else(|| s.strip_suffix(line_break))
        .unwrap_or(s);
    let mut line = String::with_capacity(s.len());
    let mut previous = ' ';
    for c in s.chars() {
        if line_break(c) || c == '\t' {
            if (previous, c) != ('\r', '\n') {
                line.push(' ');
            }
        } else if !c.is_control() {
            line.push(c);
        }
        previous = c;
    }
    line.into()
}

/// Text for several lines, with one kind of line break.
fn clean_lines(s: &str) -> Cow<'_, str> {
    let plain = |c: char| c == '\n' || c == '\t' || !c.is_control();
    if s.chars().all(plain) {
        return s.into();
    }
    let s = s.replace("\r\n", "\n").replace('\r', "\n");
    s.chars().filter(|&c| plain(c)).collect::<String>().into()
}
/// How far a line is scrolled to show a caret.
pub(super) fn scrolled(
    text: &mut Text,
    line: &str,
    size: f32,
    caret: usize,
    width: f32,
    mirrored: bool,
) -> f32 {
    let laid = Line::new(text, line, size);
    laid.scroll(text, caret, width, mirrored)
}

impl Editor {
    /// Largest possible limit.
    fn most(&self) -> usize {
        self.area.as_ref().map_or(LIMIT, |_| area::LIMIT)
    }
    /// Whether this can be the whole value.
    pub(super) fn accepts(&self, s: &str) -> bool {
        if self.area.is_none() {
            return valid(s, self.limit);
        }
        let allowed = |c: char| !c.is_control() || c == '\t' || line_break(c);
        s.len() <= self.limit && s.chars().all(allowed)
    }
    /// What is on screen changed, apart from the caret and selection.
    pub(super) fn touch_text(&mut self) {
        self.geometry = None;
        if let Some(area) = &mut self.area {
            area.stale = true;
            area.column = None;
        }
    }
    pub(super) fn move_to_start(&mut self) {
        (self.anchor, self.caret) = (0, 0);
    }
    /// The value of a text area with the composition.
    pub(super) fn displayed<'a>(&self, value: &'a str) -> Cow<'a, str> {
        if self.composition.is_empty() {
            return value.into();
        }
        let mut text = value.to_owned();
        text.replace_range(self.selection(), &self.composition);
        text.into()
    }
    pub(super) fn displayed_caret(&self) -> usize {
        if self.composition.is_empty() {
            return self.caret;
        }
        self.selection().start + self.ime_cursor.unwrap_or(self.composition.len())
    }
    /// Selection or composition.
    pub(super) fn highlighted(&self) -> Range<usize> {
        let selection = self.selection();
        if self.composition.is_empty() {
            return selection;
        }
        selection.start..selection.start + self.composition.len()
    }
    pub(super) fn new(len: usize) -> Self {
        Self {
            anchor: len,
            caret: len,
            composition: String::new(),
            ime_cursor: None,
            limit: LIMIT,
            masked: false,
            read_only: false,
            truncated: 0,
            history: History::default(),
            grain: Grain::Character,
            area: None,
            geometry: None,
        }
    }
    /// The value was replaced from outside. Settings remain.
    pub(super) fn reset(&mut self, len: usize) {
        *self = Self {
            limit: self.limit,
            masked: self.masked,
            read_only: self.read_only,
            area: self.area.take(),
            ..Self::new(len)
        };
        self.touch_text();
    }
    pub(super) fn selection(&self) -> Range<usize> {
        self.anchor.min(self.caret)..self.anchor.max(self.caret)
    }
    /// End a composition and the current undo step.
    pub(super) fn cancel(&mut self) {
        if !self.composition.is_empty() {
            self.touch_text();
        }
        if let Some(area) = &mut self.area {
            area.column = None;
        }
        self.composition.clear();
        self.ime_cursor = None;
        self.history.open = false;
    }
    /// The committed value as it may be shown.
    pub fn shown<'a>(&self, value: &'a str) -> Cow<'a, str> {
        if self.masked {
            Cow::Owned(MASK.repeat(value.graphemes(true).count()))
        } else {
            value.into()
        }
    }
    /// Text on screen with its caret and highlighted range, which is the
    /// composition if there is one.
    fn display(&self, value: &str) -> (String, usize, Range<usize>) {
        let mut line = value.to_owned();
        let selection = self.selection();
        let (mut caret, mut range) = (self.caret, selection.clone());
        if !self.composition.is_empty() {
            let start = selection.start;
            line.replace_range(selection, &self.composition);
            caret = start + self.ime_cursor.unwrap_or(self.composition.len());
            range = start..start + self.composition.len();
        }
        if self.masked {
            let dots = |i: usize| line[..i].graphemes(true).count() * MASK.len();
            (caret, range) = (dots(caret), dots(range.start)..dots(range.end));
            line = MASK.repeat(line.graphemes(true).count());
        }
        (line, caret, range)
    }
    /// Anchor and caret in the text of [`shown`](Self::shown).
    pub fn shown_selection(&self, value: &str) -> (usize, usize) {
        let place = |i: usize| {
            if self.masked {
                value[..i].graphemes(true).count() * MASK.len()
            } else {
                i
            }
        };
        (place(self.anchor), place(self.caret))
    }
    /// Where word movement stops in the text of [`shown`](Self::shown).
    pub fn word_starts(&self, shown: &str) -> Vec<usize> {
        if self.masked {
            return Vec::new();
        }
        word_starts(shown).map(|i| boundary(shown, i)).collect()
    }
    /// Position in the value for one in the displayed text.
    fn undisplay(&self, value: &str, i: usize) -> usize {
        if self.masked {
            let mut starts = value.grapheme_indices(true).map(|(i, _)| i);
            starts.nth(i / MASK.len()).unwrap_or(value.len())
        } else {
            boundary(value, i)
        }
    }
    /// New caret for a movement, None for other commands.
    fn motion(&self, s: &str, command: &Edit<'_>, extend: bool) -> Option<usize> {
        let selection = self.selection();
        let collapse = !extend && !selection.is_empty();
        let caret = self.caret;
        let lines = self.area.is_some();
        Some(match command {
            Edit::Home if lines => self.line_edge(s, false),
            Edit::End if lines => self.line_edge(s, true),
            Edit::Home | Edit::TextStart => 0,
            Edit::End | Edit::TextEnd => s.len(),
            Edit::Left if collapse => selection.start,
            Edit::Right if collapse => selection.end,
            Edit::Left => s[..caret]
                .grapheme_indices(true)
                .next_back()
                .map_or(0, |(i, _)| i),
            Edit::Right => boundary(s, caret + 1),
            // Words in a masked field would tell where its spaces are.
            Edit::WordLeft if self.masked => 0,
            Edit::WordRight if self.masked => s.len(),
            // Only the line with the caret has to be read. The next movement
            // goes over the line break.
            Edit::WordLeft if lines => {
                let line = line_start(s, caret);
                if line == caret {
                    return self.motion(s, &Edit::Left, true);
                }
                let start = word_starts(&s[line..line_end(s, caret)])
                    .rev()
                    .find(|&i| line + i < caret);
                boundary(s, line + start.unwrap_or(0))
            }
            Edit::WordRight if lines => {
                let (line, end) = (line_start(s, caret), line_end(s, caret));
                if end == caret {
                    return self.motion(s, &Edit::Right, true);
                }
                let start = word_starts(&s[line..end]).find(|&i| line + i > caret);
                boundary(s, start.map_or(end, |i| line + i))
            }
            Edit::WordLeft => {
                let start = word_starts(s).rev().find(|&i| i < caret);
                boundary(s, start.unwrap_or(0))
            }
            Edit::WordRight => {
                let start = word_starts(s).find(|&i| i > caret);
                boundary(s, start.unwrap_or(s.len()))
            }
            _ => return None,
        })
    }
}

impl Ui {
    pub fn text_input(&mut self, value: &str) -> Option<Id> {
        if !valid(value, LIMIT) {
            return None;
        }
        let slot = self.insert(value.to_owned(), 18., Align::Start);
        self.controls.content_mut(slot).editor = Some(Box::new(Editor::new(value.len())));
        self.controls.node_mut(slot).target = true;
        let id = self.id(slot);
        self.fields.push(id);
        Some(id)
    }
    fn editor_mut(&mut self, id: Id) -> Option<&mut Editor> {
        self.control_mut(id)?.editor.as_deref_mut()
    }
    /// Whether a control is a text field.
    pub fn is_text_field(&self, id: Id) -> bool {
        self.slot(id)
            .is_some_and(|s| self.controls.content(s).editor.is_some())
    }
    /// Hint shown while the field is empty. Set an accessible name as well.
    pub fn set_placeholder(&mut self, id: Id, text: impl Into<String>) {
        if let Some(c) = self.control_mut(id) {
            c.placeholder = Some(text.into());
            self.changed(id);
        }
    }
    /// Largest value in UTF-8 bytes, 4096 by default and at most, or one MiB
    /// in a [`text_area`](Self::text_area). Insertions
    /// are cut off there, other values beyond it are rejected. Returns false
    /// when `id` is no text field, already holds more or `bytes` is too large.
    pub fn set_max_len(&mut self, id: Id, bytes: usize) -> bool {
        let Some(c) = self.control_mut(id) else {
            return false;
        };
        let fits = c.text.len() <= bytes;
        match &mut c.editor {
            Some(editor) if fits && bytes <= editor.most() => {
                editor.limit = bytes;
                true
            }
            _ => false,
        }
    }
    /// Show dots instead of the value, for passwords. The value is also kept
    /// from the clipboard and assistive technology. [`Ui::text`] returns it.
    pub fn set_masked(&mut self, id: Id, masked: bool) {
        if let Some(editor) = self.editor_mut(id)
            && editor.area.is_none()
            && std::mem::replace(&mut editor.masked, masked) != masked
        {
            editor.touch_text();
            self.changed(id);
        }
    }
    /// Refuse changes by the user but keep focus, selection and copying.
    pub fn set_read_only(&mut self, id: Id, read_only: bool) {
        if let Some(editor) = self.editor_mut(id)
            && std::mem::replace(&mut editor.read_only, read_only) != read_only
        {
            editor.cancel();
            self.changed(id);
        }
    }
    /// Bytes that the last edit of this field left out because it was full.
    pub fn truncated(&self, id: Id) -> usize {
        let editor = self
            .slot(id)
            .and_then(|s| self.controls.content(s).editor.as_ref());
        editor.map_or(0, |e| e.truncated)
    }
    pub fn hovering_text(&self) -> bool {
        self.hover
            .is_some_and(|id| self.control(id).editor.is_some())
    }
    pub fn dragging_text(&self) -> bool {
        self.pressed.is_some() && self.pressed == self.editing()
    }
    /// For hosts that let the caret blink: show or hide the one in the focused
    /// field. Edits, caret movement and a new focus show it again. Returns
    /// whether to redraw. Assistive technology is not told.
    pub fn set_caret_visible(&mut self, visible: bool) -> bool {
        let Some(id) = self.editing() else {
            return false;
        };
        let hidden = (!visible).then_some(id);
        if self.caret_hidden == hidden {
            return false;
        }
        self.caret_hidden = hidden;
        self.mark(id);
        true
    }
    /// The text field that gets typed text. None while a menu or list is open,
    /// which takes all keys.
    pub fn editing(&self) -> Option<Id> {
        let focus = self.focus.filter(|_| self.overlays.popups.is_empty());
        focus.filter(|&id| self.control(id).editor.is_some())
    }
    fn active(&self) -> Option<(&str, &Editor)> {
        let c = self.control(self.editing()?);
        Some((&c.text, c.editor.as_deref()?))
    }
    /// Whether the focused field would take this text unchanged and in full.
    pub fn accepts_insertion(&self, text: &str) -> bool {
        self.active().is_some_and(|(value, e)| {
            let kept = value.len() - e.selection().len();
            !e.read_only && e.accepts(text) && kept + text.len() <= e.limit
        })
    }
    /// Selection for the clipboard. None in a masked field.
    pub fn selected_text(&self) -> Option<&str> {
        let (value, e) = self.active()?;
        value.get(e.selection()).filter(|_| !e.masked)
    }
    /// Whether [`Edit::Undo`] would change the focused field.
    pub fn can_undo(&self) -> bool {
        self.active()
            .is_some_and(|(_, e)| !e.read_only && !e.history.done.is_empty())
    }
    pub fn can_redo(&self) -> bool {
        self.active()
            .is_some_and(|(_, e)| !e.read_only && !e.history.undone.is_empty())
    }
    /// Apply a command to the focused field. Returns whether it changed.
    pub fn edit(&mut self, command: Edit<'_>, extend: bool) -> bool {
        let Some(id) = self.editing() else {
            return false;
        };
        if let Edit::Preedit(text, _) = command
            && !self.accepts_insertion(text)
        {
            return false;
        }
        let mirrored = self.mirrored();
        let Some(Control {
            text: s,
            editor: Some(e),
            ..
        }) = self.control_mut(id)
        else {
            return false;
        };
        let mut column = None;
        let composing = !e.composition.is_empty();
        let old = (e.anchor, e.caret);
        e.truncated = 0;
        match command {
            Edit::Cancel => {
                e.cancel();
                if composing {
                    self.changed(id);
                }
                return composing;
            }
            Edit::Preedit(text, cursor) => {
                let cursor = cursor.filter(|&i| text.is_char_boundary(i));
                if e.composition == text && e.ime_cursor == cursor {
                    return false;
                }
                e.cancel();
                text.clone_into(&mut e.composition);
                e.ime_cursor = cursor;
                e.touch_text();
                if let Some(area) = &mut e.area {
                    area.reveal = true;
                }
                self.changed(id);
                return true;
            }
            Edit::SelectAll => (e.anchor, e.caret) = (0, s.len()),
            Edit::Undo | Edit::Redo => {
                let redo = matches!(command, Edit::Redo);
                if e.read_only {
                    return false;
                }
                let step = if redo {
                    e.history.undone.pop()
                } else {
                    e.history.done.pop_back()
                };
                return step.is_some_and(|step| self.replay(id, step, redo));
            }
            Edit::Up | Edit::Down | Edit::PageUp | Edit::PageDown => {
                let Some((caret, x)) = e.vertical(s, &command, extend, mirrored) else {
                    return false;
                };
                (e.caret, column) = (caret, x);
                if !extend {
                    e.anchor = caret;
                }
            }
            _ => {
                if let Some(caret) = e.motion(s, &command, extend) {
                    e.caret = caret;
                    if !extend {
                        e.anchor = caret;
                    }
                } else {
                    return self.replace_selection(id, command);
                }
            }
        }
        e.cancel();
        e.grain = Grain::Character;
        if let Some(area) = &mut e.area {
            // Pressing a key brings the caret back into view in any case.
            (area.column, area.reveal) = (column, true);
        }
        let changed = composing || old != (e.anchor, e.caret);
        if changed {
            self.changed(id);
        }
        changed
    }
    /// Insert and delete commands.
    fn replace_selection(&mut self, id: Id, command: Edit<'_>) -> bool {
        let Some(Control {
            text: s,
            editor: Some(e),
            ..
        }) = self.control_mut(id)
        else {
            return false;
        };
        if e.read_only {
            return false;
        }
        let mut range = e.selection();
        let empty = range.is_empty();
        let to = |command| {
            let end = e.motion(s, &command, true).unwrap_or(e.caret);
            e.caret.min(end)..e.caret.max(end)
        };
        let mut merge = Merge::Never;
        let mut text = Cow::Borrowed("");
        match command {
            Edit::Insert(raw) => {
                text = if e.area.is_some() {
                    clean_lines(raw)
                } else {
                    clean(raw)
                };
                if text.is_empty() && !raw.is_empty() {
                    return false;
                }
                let room = e.limit.saturating_sub(s.len() - range.len());
                let fitting = prefix(&text, room).len();
                e.truncated = text.len() - fitting;
                if fitting == 0 && !text.is_empty() {
                    return false;
                }
                text = Cow::Owned(text[..fitting].to_owned());
                if text.graphemes(true).count() == 1 {
                    merge = Merge::Typing;
                }
            }
            Edit::Backspace if empty => {
                range = to(Edit::Left);
                merge = Merge::Backspace;
            }
            Edit::Delete if empty => {
                range = to(Edit::Right);
                merge = Merge::Delete;
            }
            Edit::BackspaceWord if empty => range = to(Edit::WordLeft),
            Edit::DeleteWord if empty => range = to(Edit::WordRight),
            _ => {}
        }
        let composing = !e.composition.is_empty();
        let change = Change {
            at: range.start,
            removed: s[range].to_owned(),
            inserted: text.into_owned(),
            before: (e.anchor, e.caret),
            merge,
        };
        if composing {
            e.touch_text();
        }
        if let Some(area) = &mut e.area {
            area.reveal = true;
        }
        // Typing continues its undo step, so only the composition ends here.
        e.composition.clear();
        e.ime_cursor = None;
        e.grain = Grain::Character;
        let caret = change.at + change.inserted.len();
        if change.removed == change.inserted {
            let moved = e.caret != caret || e.anchor != caret;
            (e.anchor, e.caret) = (caret, caret);
            if moved || composing {
                self.changed(id);
            }
            return moved || composing;
        }
        let (at, len, text) = (change.at, change.removed.len(), change.inserted.clone());
        self.apply(id, at, len, &text, |e, caret| {
            (e.anchor, e.caret) = (caret, caret);
            e.history.push(change, e.limit);
        })
    }
    /// Move one step between the undo and redo stacks.
    fn replay(&mut self, id: Id, step: Change, redo: bool) -> bool {
        let (from, to) = if redo {
            (&step.removed, &step.inserted)
        } else {
            (&step.inserted, &step.removed)
        };
        let (at, len, text) = (step.at, from.len(), to.clone());
        let (bytes, before) = (step.bytes(), step.before);
        let done = self.apply(id, at, len, &text, |e, caret| {
            e.cancel();
            e.grain = Grain::Character;
            (e.anchor, e.caret) = if redo { (caret, caret) } else { before };
        });
        if let Some(e) = self.editor_mut(id) {
            // A refused step stays where it was.
            if redo == done {
                e.history.done.push_back(step);
            } else {
                e.history.undone.push(step);
            }
            if done && redo {
                e.history.bytes += bytes;
            } else if done {
                e.history.bytes -= bytes;
            }
        }
        done
    }
    /// Replace `len` bytes at `at` and update the editor with the caret behind
    /// the new text. False when another field on the same signal refuses the
    /// value.
    fn apply(
        &mut self,
        id: Id,
        at: usize,
        len: usize,
        text: &str,
        update: impl FnOnce(&mut Editor, usize),
    ) -> bool {
        let Some(c) = self.control_mut(id) else {
            return false;
        };
        if c.signal.is_none()
            && let Some(e) = &mut c.editor
        {
            if c.text.len() - len + text.len() > e.limit {
                return false;
            }
            c.text.replace_range(at..at + len, text);
            update(e, boundary(&c.text, at + text.len()));
            e.touch_text();
            if let Some(area) = &mut e.area {
                area.reveal = true;
            }
            self.changed(id);
            self.resized(id);
            self.edited(id);
            return true;
        }
        let mut value = c.text.clone();
        value.replace_range(at..at + len, text);
        // Setting the value resets every editor on it, except this one.
        let editor = c.editor.take();
        let done = self.set_text(id, &value);
        if let (Some(c), Some(mut editor)) = (self.control_mut(id), editor) {
            if done {
                update(&mut editor, boundary(&value, at + text.len()));
            }
            c.editor = Some(editor);
        }
        self.changed(id);
        if done {
            self.edited(id);
        }
        done
    }
    fn edited(&mut self, id: Id) {
        // The value of a number field changes later.
        if !matches!(self.state(id), Some(widget::Widget::Number { .. })) {
            self.events.push(Event::Edited(id));
        }
    }
    /// Place the caret for a press or drag at a logical window position.
    /// Extending after a double click goes on by words.
    pub fn caret_at(&mut self, text: &mut Text, v: Viewport, x: f32, extend: bool) {
        if extend && self.editing().is_some_and(|id| self.holds_link(id)) {
            return;
        }
        self.click_at(text, v, x, 1, extend);
    }
    /// Like [`caret_at`](Self::caret_at) with the number of clicks in quick
    /// succession: two select a word and three everything, or one line of a
    /// [`text_area`](Self::text_area). There the vertical position is that of
    /// the last [`Input::Move`].
    pub fn click_at(&mut self, text: &mut Text, v: Viewport, x: f32, clicks: u32, extend: bool) {
        let Some(slot) = self.editing().and_then(|id| self.slot(id)) else {
            return;
        };
        let (id, y) = (self.id(slot), self.pointer.map_or(0., |p| p.1));
        if self.stepper(id, x, y).is_some() {
            return;
        }
        if self.dragging_bar(id) {
            return;
        }
        let r = self.text_area_room(slot, v.scale());
        let mirrored = self.mirrored();
        let font = self.font(self.controls.content(slot));
        let c = self.controls.content_mut(slot);
        let Some(e) = c.editor.as_mut() else { return };
        e.cancel();
        let lines = e.area.is_some();
        let hit = if lines {
            self.click_area(slot, text, v.scale(), x)
        } else {
            let size = (font * v.scale()).min(r.h / 1.4);
            let (line, caret, _) = e.display(&c.text);
            let laid = Line::new(text, &line, size);
            let scroll = laid.scroll(text, caret, r.w, mirrored);
            laid.hit(text, x * v.scale() - r.x + scroll)
        };
        let c = self.controls.content_mut(slot);
        let Some(e) = c.editor.as_mut() else { return };
        if let Some(hit) = hit {
            if let Some(area) = &mut e.area {
                area.reveal = true;
            }
            let at = e.undisplay(&c.text, hit);
            // Masked words would tell where the spaces are.
            let word = if e.masked {
                0..c.text.len()
            } else if lines {
                let start = line_start(&c.text, hit);
                let line = &c.text[start..line_end(&c.text, hit)];
                let word = if clicks > 2 {
                    0..line.len()
                } else {
                    word_at(line, hit - start)
                };
                start + word.start..start + word.end
            } else {
                word_at(&c.text, hit)
            };
            match (clicks, extend) {
                (0 | 1, false) => {
                    e.grain = Grain::Character;
                    (e.anchor, e.caret) = (at, at);
                }
                (0 | 1, true) => match &e.grain {
                    Grain::Character => e.caret = at,
                    Grain::Word(first) => {
                        (e.anchor, e.caret) = if word.start < first.start {
                            (first.end, word.start)
                        } else {
                            (first.start, word.end.max(first.end))
                        }
                    }
                    Grain::All => {}
                },
                (3, _) if lines => {
                    (e.anchor, e.caret) = (word.start, word.end);
                    e.grain = Grain::Word(word);
                }
                (2, _) => {
                    (e.anchor, e.caret) = (word.start, word.end);
                    e.grain = Grain::Word(word);
                }
                _ => {
                    (e.anchor, e.caret) = (0, c.text.len());
                    e.grain = Grain::All;
                }
            }
        }
        self.changed(self.id(slot));
    }
    /// Select between two offsets in the displayed text.
    pub(super) fn select_shown(&mut self, id: Id, anchor: usize, caret: usize) -> bool {
        let Some(Control {
            text,
            editor: Some(e),
            ..
        }) = self.control_mut(id)
        else {
            return false;
        };
        let selection = (e.undisplay(text, anchor), e.undisplay(text, caret));
        if selection == (e.anchor, e.caret) {
            return false;
        }
        e.cancel();
        e.grain = Grain::Character;
        (e.anchor, e.caret) = selection;
        if let Some(area) = &mut e.area {
            area.reveal = true;
        }
        self.changed(id);
        true
    }
    /// Where the text of a field is, in physical pixels.
    pub(super) fn text_area_room(&self, slot: Slot, scale: f32) -> Rect {
        let bounds = self.controls.node(slot).rect.scale(scale);
        let c = self.controls.content(slot);
        if let Some(area) = c.editor.as_ref().and_then(|e| e.area.as_ref()) {
            return self.area_room(bounds, area.framed, scale);
        }
        let r = interior(bounds, scale);
        if !matches!(c.widget.as_deref(), Some(widget::Widget::Number { .. })) {
            return r;
        }
        let taken = ((widget::STEPPER - 4.) * scale).min(r.w * 0.5);
        let x = if self.mirrored() { r.x + taken } else { r.x };
        Rect::new(x, r.y, r.w - taken, r.h)
    }
    /// Where an input method should place its window: at the focused field, or
    /// at the caret in a [`text_area`](Self::text_area).
    pub fn input_bounds(&self) -> Option<Rect> {
        let id = self.editing()?;
        self.area_caret(id).or_else(|| self.clip(self.slot(id)?))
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
        let Some(editor) = &c.editor else { return };
        let bounds = node.rect.scale(scale);
        let focused = self.focus == Some(node.id);
        if editor.area.as_ref().is_some_and(|a| !a.framed) {
            return self.draw_area(item, t, text, scene, scale);
        }
        scene.fill_clipped(
            bounds,
            4. * scale,
            rgb(if focused { t.accent } else { t.secondary }),
            clip,
        );
        scene.fill_clipped(bounds.inset(scale), 3. * scale, rgb(t.surface), clip);
        if matches!(c.widget.as_deref(), Some(widget::Widget::Number { .. })) {
            self.draw_steppers(item, t, scene, scale);
        }
        if editor.area.is_some() {
            return self.draw_area(item, t, text, scene, scale);
        }
        let r = self.text_area_room(item.slot, scale);
        let Some(clip) = clip.intersect(r) else {
            return;
        };
        let size = (self.font(c) * scale).min(r.h / 1.4);
        let (line, caret, selection) = editor.display(&c.text);
        let laid = Line::new(text, &line, size);
        // Without the focus a long value shows its start.
        let shown = if focused { caret } else { 0 };
        let scroll = laid.scroll(text, shown, r.w, self.mirrored());
        let x = (r.x - scroll).round();
        if focused {
            let mut tint = rgb(t.accent);
            tint[3] = 90;
            for (left, w) in laid.spans(text, selection) {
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
                let free = r.w - image.size().0 as f32;
                scene.blit(r.x + free * self.offset(Align::Start), y, image, clip);
            }
        }
        let mut fg = rgb(t.foreground);
        if !item.enabled {
            fg[3] = 100
        }
        for part in &laid.parts {
            if x + part.x < clip.x + clip.w
                && x + part.x + part.w > clip.x
                && let Some(image) = text.label(&line[part.range.clone()], size, fg)
            {
                let y = r.y + (r.h - image.size().1 as f32) * 0.5;
                scene.blit(x + part.x, y, image, clip);
            }
        }
        if focused && self.caret_hidden != Some(node.id) {
            let caret = laid.position(text, caret);
            scene.fill_clipped(
                Rect::new(x + caret, r.y, scale.max(1.), r.h),
                0.,
                rgb(t.foreground),
                clip,
            );
        }
    }
}

/// Text area of a field in physical pixels.
fn interior(r: Rect, scale: f32) -> Rect {
    let (x, y) = ((8. * scale).min(r.w * 0.1), 4. * scale);
    Rect::new(r.x + x, r.y + y, r.w - 2. * x, r.h - 2. * y)
}

/// A shaped line in parts of bounded length, so that a long value costs only
/// its visible bitmaps and an edit reshapes little. Extents come from the
/// cache of [`Text::spans`].
struct Line<'a> {
    text: &'a str,
    size: f32,
    parts: Vec<Part>,
    /// Visual and logical order differ, which needs the full layout.
    bidirectional: bool,
}
struct Part {
    range: Range<usize>,
    x: f32,
    w: f32,
}
const PART: usize = 128;

fn right_to_left(c: char) -> bool {
    matches!(c,
        '\u{590}'..='\u{8ff}' | '\u{200f}' | '\u{202b}' | '\u{202e}' | '\u{2067}' |
        '\u{fb1d}'..='\u{fdff}' | '\u{fe70}'..='\u{feff}' |
        '\u{10800}'..='\u{10fff}' | '\u{1e800}'..='\u{1efff}')
}
/// Cut behind the last space that fits, where no glyphs join.
fn cut(s: &str) -> usize {
    let part = prefix(s, PART);
    if part.len() == s.len() {
        return s.len();
    }
    match part.rfind(' ') {
        Some(space) => boundary(s, space + 1),
        // A single grapheme can be longer than a part.
        None if part.is_empty() => boundary(s, 1),
        None => part.len(),
    }
}
impl<'a> Line<'a> {
    fn new(shaper: &mut Text, text: &'a str, size: f32) -> Self {
        let bidirectional = text.chars().any(right_to_left);
        let mut line = Self {
            text,
            size,
            parts: Vec::new(),
            bidirectional,
        };
        let (mut start, mut x) = (0, 0.);
        while start < text.len() {
            let end = if bidirectional {
                text.len()
            } else {
                start + cut(&text[start..])
            };
            let w = extent(shaper, &text[start..end], size, 0..end - start)
                .iter()
                .map(|s| s.1)
                .sum();
            let range = start..end;
            line.parts.push(Part { range, x, w });
            x += w;
            start = end;
        }
        line
    }
    /// Horizontal position of a byte offset.
    fn position(&self, shaper: &mut Text, i: usize) -> f32 {
        if self.bidirectional {
            let g = shaper.line_geometry(self.text, self.size, i, i..i, None);
            return g.map_or(0., |g| g.caret);
        }
        let Some(part) = self.parts.iter().find(|p| p.range.contains(&i)) else {
            return self.parts.last().map_or(0., |p| p.x + p.w);
        };
        let before = part.range.start..i;
        let line = &self.text[part.range.clone()];
        let spans = extent(shaper, line, self.size, 0..before.len());
        part.x + spans.iter().map(|s| s.1).sum::<f32>()
    }
    /// Offset that keeps the caret in view. Negative for a short line at the
    /// right edge of a mirrored field.
    fn scroll(&self, shaper: &mut Text, caret: usize, width: f32, mirrored: bool) -> f32 {
        let end = self.parts.last().map_or(0., |p| p.x + p.w);
        if mirrored && end + 2. < width {
            return end + 2. - width;
        }
        (self.position(shaper, caret) - width + 2.).max(0.)
    }
    fn spans(&self, shaper: &mut Text, range: Range<usize>) -> Vec<(f32, f32)> {
        let mut spans = Vec::new();
        for part in &self.parts {
            let (start, end) = (part.range.start, part.range.end);
            let (a, b) = (range.start.max(start), range.end.min(end));
            if a < b {
                let line = &self.text[start..end];
                let found = extent(shaper, line, self.size, a - start..b - start);
                spans.extend(found.iter().map(|s| (part.x + s.0, s.1)));
            }
        }
        spans
    }
    /// Byte offset nearest to a horizontal position. None for an empty line.
    fn hit(&self, shaper: &mut Text, x: f32) -> Option<usize> {
        let part = self
            .parts
            .iter()
            .find(|p| x < p.x + p.w)
            .or(self.parts.last())?;
        let line = &self.text[part.range.clone()];
        let hit = shaper.line_geometry(line, self.size, 0, 0..0, Some(x - part.x))?;
        Some(part.range.start + hit.hit?)
    }
}
fn extent(
    shaper: &mut Text,
    line: &str,
    size: f32,
    range: Range<usize>,
) -> std::sync::Arc<[(f32, f32)]> {
    if range.is_empty() {
        return [].into();
    }
    shaper.spans(line, size, &[(range.start as u32, range.end as u32)])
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
    #[test]
    fn blinking_caret() {
        let (mut u, id) = field("ab");
        let v = Viewport::new(220, 40, 1.).unwrap();
        let mut text = Text::default();
        let mut shot = |u: &Ui| {
            let mut pixels = vec![0; 8800];
            let scene = u.scene(v, &mut text);
            scene.paint(&mut pixels, v.bounds()).unwrap();
            pixels
        };
        let other = u.text_input("").unwrap();
        u.set_bounds(other, Rect::new(300., 0., 50., 40.));
        let shown = shot(&u);
        u.take_damage(v);
        u.semantics_update(v, "");
        u.take_semantics_change();
        assert!(!u.set_caret_visible(true));
        assert!(u.set_caret_visible(false) && !u.set_caret_visible(false));
        assert_eq!(u.take_damage(v), u.bounds(id));
        assert!(!u.take_semantics_change() && u.semantics_update(v, "").is_none());
        assert_ne!(shot(&u), shown);
        // Everything the user does shows it again.
        u.edit(Edit::Left, false);
        u.edit(Edit::Right, false);
        assert_eq!(shot(&u), shown);
        assert!(!u.set_caret_visible(true) && u.set_caret_visible(false));
        u.edit(Edit::Insert("c"), false);
        assert!(!u.set_caret_visible(true) && u.set_caret_visible(false));
        for next in [other, id] {
            u.input(Input::Focus(next));
            assert!(!u.set_caret_visible(true));
        }
        u.input(Input::Down);
        assert_eq!(u.focused(), None);
        assert!(!u.set_caret_visible(false) && !u.set_caret_visible(true));
    }
    fn field(value: &str) -> (Ui, Id) {
        let mut u = Ui::default();
        let id = u.text_input(value).unwrap();
        u.set_bounds(id, Rect::new(0., 0., 220., 40.));
        u.input(Input::Focus(id));
        (u, id)
    }
    fn typed(u: &mut Ui, text: &str) {
        for g in text.graphemes(true) {
            assert!(u.edit(Edit::Insert(g), false));
        }
    }
    #[test]
    fn pasting_cleans_and_truncates() {
        let (mut u, id) = field("");
        assert!(u.edit(
            Edit::Insert("two\r\nlines\tand\u{2028}more\u{7}\r\n"),
            false
        ));
        assert_eq!(u.text(id), Some("two lines and more"));
        assert_eq!(u.truncated(id), 0);
        u.edit(Edit::SelectAll, false);
        assert!(!u.edit(Edit::Insert("\n"), false), "nothing to insert");
        assert_eq!(u.selected_text(), Some("two lines and more"));

        assert!(!u.set_max_len(id, 5), "already longer");
        assert!(!u.set_max_len(id, LIMIT + 1));
        assert!(u.set_text(id, "ab") && u.set_max_len(id, 9));
        // The family takes 11 bytes and must not be split.
        assert!(!u.edit(Edit::Insert("👩‍💻"), false));
        assert_eq!((u.text(id), u.truncated(id)), (Some("ab"), 11));
        assert!(u.edit(Edit::Insert("ééé👩‍💻"), false));
        assert_eq!((u.text(id), u.truncated(id)), (Some("abééé"), 11));
        assert!(!u.accepts_insertion("xy") && u.accepts_insertion("x"));
        u.edit(Edit::Left, false);
        assert_eq!(u.truncated(id), 0);
        // Values that must match a source are not altered.
        assert!(!u.set_text(id, "0123456789") && !u.set_text(id, "a\tb"));
        let long = u.text_signal("0123456789");
        assert!(!u.bind_text(id, long));
        assert_eq!(u.publish([(long, "x")]), Some(true));
        assert!(u.bind_text(id, long));
        assert_eq!(u.publish([(long, "0123456789")]), None);

        let (mut u, id) = field("");
        assert!(u.edit(Edit::Insert(&"x".repeat(5000)), false));
        assert_eq!((u.text(id).unwrap().len(), u.truncated(id)), (4096, 904));
    }
    #[test]
    fn undo_joins_typing_and_stays_bounded() {
        let (mut u, id) = field("");
        assert!(!u.can_undo() && !u.edit(Edit::Undo, false));
        typed(&mut u, "one two");
        u.edit(Edit::Insert("pasted text"), false);
        u.edit(Edit::Backspace, false);
        u.edit(Edit::Backspace, false);
        u.edit(Edit::Home, false);
        u.edit(Edit::Delete, false);
        assert_eq!(u.text(id), Some("ne twopasted te"));
        for expected in [
            "one twopasted te",
            "one twopasted text",
            "one two",
            "one ",
            "",
        ] {
            assert!(u.edit(Edit::Undo, false));
            assert_eq!(u.text(id), Some(expected));
        }
        assert!(!u.can_undo() && u.can_redo());
        for _ in 0..4 {
            assert!(u.edit(Edit::Redo, false));
        }
        assert_eq!(u.text(id), Some("one twopasted te"));
        typed(&mut u, "!");
        assert!(!u.can_redo(), "a new change replaces the undone ones");

        // Undo restores a replaced selection, for every field on a signal.
        let signal = u.text_signal("");
        let label = u.label("", 10., Align::Start);
        u.set_text(id, "abc");
        assert!(!u.can_undo(), "the application replaced the value");
        u.publish([(signal, "abc")]);
        assert!(u.bind_text(id, signal) && u.bind_text(label, signal));
        u.edit(Edit::Left, true);
        typed(&mut u, "xy");
        assert_eq!(u.text(label), Some("abxy"));
        assert!(u.edit(Edit::Undo, false));
        assert_eq!((u.text(label), u.selected_text()), (Some("abc"), Some("c")));

        let big = "z".repeat(4000);
        for _ in 0..300 {
            u.edit(Edit::SelectAll, false);
            u.edit(Edit::Insert(&big), false);
            u.edit(Edit::SelectAll, false);
            u.edit(Edit::Insert("-"), false);
            let history = &u.active().unwrap().1.history;
            assert!(history.done.len() <= History::STEPS && history.bytes <= History::BYTES);
        }
    }
    #[test]
    fn random_edits_undo_and_redo_exactly() {
        let mut seed = 7u64;
        let mut below = |n: u64| {
            seed = seed.wrapping_mul(0x5851_F42D_4C95_7F2D).wrapping_add(11);
            (seed >> 33) % n
        };
        for _ in 0..200 {
            let (mut u, id) = field("start here");
            for _ in 0..25 {
                let extend = below(3) == 0;
                let command = match below(14) {
                    0..=3 => Edit::Insert(["a", " ", "é", "👩‍💻"][below(4) as usize]),
                    4 => Edit::Insert("some words"),
                    5 => Edit::Backspace,
                    6 => Edit::Delete,
                    7 => Edit::BackspaceWord,
                    8 => Edit::DeleteWord,
                    9 => Edit::Left,
                    10 => Edit::WordLeft,
                    11 => Edit::WordRight,
                    12 => Edit::Home,
                    _ => Edit::Undo,
                };
                u.edit(command, extend);
            }
            // A last change makes this the newest state.
            typed(&mut u, "!");
            let end = u.text(id).unwrap().to_owned();
            while u.edit(Edit::Undo, false) {}
            assert_eq!(u.text(id), Some("start here"));
            while u.edit(Edit::Redo, false) {}
            assert_eq!(u.text(id), Some(&*end));
        }
    }
    #[test]
    fn words_move_select_and_delete() {
        let (mut u, id) = field("one, two  üç");
        let caret = |u: &Ui| u.active().unwrap().1.caret;
        let mut stops = Vec::new();
        while u.edit(Edit::WordLeft, false) {
            stops.push(caret(&u));
        }
        assert_eq!(stops, [10, 5, 3, 0]);
        u.edit(Edit::WordRight, false);
        u.edit(Edit::WordRight, true);
        assert_eq!(u.selected_text(), Some(", "));
        u.edit(Edit::End, false);
        assert!(u.edit(Edit::BackspaceWord, false));
        assert_eq!(u.text(id), Some("one, two  "));
        u.edit(Edit::Home, false);
        assert!(u.edit(Edit::DeleteWord, false));
        assert_eq!(u.text(id), Some(", two  "));

        let (mut u, _) = field("one two three");
        let v = Viewport::new(220, 40, 1.).unwrap();
        let mut text = Text::default();
        let mut x = |s: &str| 8. + text.measure(s, 18.).unwrap().0;
        let (one, two, three) = (x("o"), x("one t"), x("one two th"));
        u.click_at(&mut text, v, two, 2, false);
        assert_eq!(u.selected_text(), Some("two"));
        u.caret_at(&mut text, v, three, true);
        assert_eq!(u.selected_text(), Some("two three"));
        u.caret_at(&mut text, v, one, true);
        assert_eq!(u.selected_text(), Some("one two"));
        u.click_at(&mut text, v, two, 3, false);
        u.caret_at(&mut text, v, one, true);
        assert_eq!(u.selected_text(), Some("one two three"));
        u.caret_at(&mut text, v, two, false);
        assert_eq!((u.selected_text(), caret(&u)), (Some(""), 5));
    }
    #[test]
    fn masked_and_read_only_fields_keep_their_value() {
        let (mut u, id) = field("pass wörd");
        let v = Viewport::new(220, 40, 1.).unwrap();
        let mut text = Text::default();
        let mut drawn = |u: &Ui| {
            let mut pixels = vec![0; 8800];
            u.scene(v, &mut text)
                .paint(&mut pixels, v.bounds())
                .unwrap();
            pixels
        };
        let open = drawn(&u);
        u.set_masked(id, true);
        let hidden = drawn(&u);
        assert!(hidden != open);
        u.set_text(id, "nine char");
        assert!(drawn(&u) == hidden, "same number of dots");
        u.edit(Edit::SelectAll, false);
        assert_eq!(u.selected_text(), None);
        let tree = u.semantics(v, "");
        assert_eq!(tree.nodes[0].1.role(), accesskit::Role::PasswordInput);
        assert_eq!(tree.nodes[0].1.value(), Some("•••••••••"));
        u.edit(Edit::End, false);
        u.edit(Edit::WordLeft, true);
        assert_eq!(u.active().unwrap().1.selection(), 0..9);
        u.click_at(&mut Text::default(), v, 30., 2, false);
        assert_eq!(u.active().unwrap().1.selection(), 0..9);
        typed(&mut u, "éx");
        assert_eq!(u.text(id), Some("éx"));
        // Two dots are far narrower than this position.
        u.caret_at(&mut Text::default(), v, 200., false);
        assert_eq!(u.active().unwrap().1.caret, 3);
        u.set_masked(id, false);

        u.set_read_only(id, true);
        for command in [
            Edit::Insert("x"),
            Edit::Backspace,
            Edit::DeleteWord,
            Edit::Undo,
            Edit::Preedit("x", None),
        ] {
            assert!(!u.edit(command, false));
        }
        assert!(!u.accepts_insertion("x") && !u.can_undo());
        assert!(u.edit(Edit::SelectAll, false));
        assert_eq!(u.selected_text(), Some("éx"));
        let node = u.semantics(v, "").nodes[0].1.clone();
        assert!(node.is_read_only() && !node.supports_action(accesskit::Action::SetValue));
        let value = Some(accesskit::ActionData::Value("y".into()));
        assert_eq!(u.access_value(accesskit::NodeId(id.raw()), value), None);
        assert!(u.set_text(id, "by the application"));
    }
    #[test]
    fn long_lines_are_drawn_in_parts_that_match_the_whole() {
        let mut text = Text::default();
        let prose = "The quick brown fox jumps over the lazy dog. ".repeat(9);
        let line = Line::new(&mut text, &prose, 18.);
        assert!(line.parts.len() > 2);
        for i in [0, 1, 100, 128, 200, prose.len()] {
            let whole = text.line_geometry(&prose, 18., i, i..i, None).unwrap();
            assert!((line.position(&mut text, i) - whole.caret).abs() < 0.5);
            let hit = line.hit(&mut text, whole.caret + 0.1);
            assert_eq!(hit, Some(i));
        }
        let spans = line.spans(&mut text, 100..300);
        let (first, last) = (spans[0], spans[spans.len() - 1]);
        let whole = line.position(&mut text, 300) - line.position(&mut text, 100);
        assert!((last.0 + last.1 - first.0 - whole).abs() < 0.5);
        // Visual order is not known in parts.
        let arabic = "مرحبا بالعالم ".repeat(20);
        assert_eq!(Line::new(&mut text, &arabic, 18.).parts.len(), 1);
        let endless = format!("e{}", "\u{301}".repeat(200));
        assert_eq!(Line::new(&mut text, &endless, 18.).parts.len(), 1);

        // Text far beyond the largest bitmap is still visible at the caret.
        let (mut u, _) = field(&"W".repeat(4096));
        let v = Viewport::new(220, 40, 1.).unwrap();
        for command in [Edit::End, Edit::Home] {
            u.edit(command, false);
            let mut pixels = vec![0; 8800];
            u.scene(v, &mut text)
                .paint(&mut pixels, v.bounds())
                .unwrap();
            let ink = pixels[20 * 220 + 10..20 * 220 + 205]
                .iter()
                .filter(|&&p| p != u.theme.surface);
            assert!(ink.count() > 50);
        }
    }
}
