//! Text on several lines: the editor behind [`Ui::text_area`] and read-only
//! rich text. Commands, history and selection are those of `edit`.
use super::{
    edit::{Editor, boundary, line_break, line_end, line_start},
    *,
};
use nativyra_render::{CharacterRun, ParagraphLayout, Span as Styled};
use std::{
    ops::{Range, RangeInclusive},
    sync::Arc,
};

/// Largest value of a text area in bytes.
pub(super) const LIMIT: usize = 1 << 20;
/// Lines told to assistive technology at once are this many around the caret
/// on both sides. Shorter texts are told as a whole.
const CHUNK: usize = 500;
/// Width of the scroll bar, which is always kept free.
const BAR: f32 = 12.;

/// Style of a part of a text. Where several overlap they add up, and the last
/// color counts.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Span {
    /// UTF-8 bytes. Parts outside of the text are ignored.
    pub range: Range<usize>,
    pub paint: Option<Paint>,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strikethrough: bool,
    pub monospace: bool,
    /// Color behind the text.
    pub background: Option<Paint>,
    /// Address that [`Event::Followed`] tells when the user chooses this part
    /// of a [`rich_text`](Ui::rich_text). It looks like a link only with a
    /// color or underline of its own.
    pub link: Option<Arc<str>>,
}
impl Span {
    /// A span without any style, to be used with struct update syntax.
    pub fn new(range: Range<usize>) -> Self {
        Self {
            range,
            ..Self::default()
        }
    }
}

/// What an [`Editor`] needs for more than one line.
#[derive(Default)]
pub(super) struct Area {
    pub spans: Vec<Span>,
    /// A field with a border and scroll bar instead of text on the page.
    pub framed: bool,
    /// Kept while nothing changes, which spares even the lookup in a cache.
    layout: Option<Arc<ParagraphLayout>>,
    /// Size, width and styles that the layout was made with.
    params: (f32, f32, Vec<Styled>),
    /// The text changed since.
    pub stale: bool,
    /// Logical pixels.
    offset: f64,
    /// Show the caret at the next layout.
    pub reveal: bool,
    /// Physical position that vertical movement returns to.
    pub column: Option<f32>,
    /// Pointer and offset where dragging the scroll bar began.
    grab: Option<(f32, f64)>,
    /// Physical height of the visible part.
    view: f32,
    scale: f32,
    /// Least and most lines that a layout gives a field.
    pub lines: Option<(usize, usize)>,
    /// The Enter key submits instead of breaking the line.
    pub submits: bool,
    /// Link where the pointer was pressed.
    armed: Option<Arc<str>>,
    /// Where that was, until the pointer has moved away from there.
    pressed_at: Option<(f32, f32)>,
}
impl Area {
    fn fresh(&self) -> Option<&Arc<ParagraphLayout>> {
        self.layout.as_ref().filter(|_| !self.stale)
    }
    fn limit(&self) -> f64 {
        let content = self.layout.as_ref().map_or(0., |p| p.height());
        f64::from((content - self.view).max(0.)) / f64::from(self.scale.max(0.01))
    }
}
/// How far to move a line right where fields start on the right. Lines in a
/// right-to-left script are there already.
fn shift(p: &ParagraphLayout, line: usize, width: f32, mirrored: bool) -> f32 {
    let Some(found) = p.line(line).filter(|_| mirrored) else {
        return 0.;
    };
    let parts = p.selection(found.range, line..line + 1);
    let left = parts.iter().map(|r| r.x).fold(f32::MAX, f32::min);
    let right = parts.iter().map(|r| r.x + r.w).fold(0., f32::max);
    if !parts.is_empty() && left > 0.5 || right > width - 3. {
        return 0.;
    }
    // Room for the caret behind the text.
    (width - found.width - 2.).max(0.).floor()
}
fn index_at(p: &ParagraphLayout, x: f32, y: f32, width: f32, mirrored: bool) -> usize {
    let line = (y / p.line_height()).max(0.) as usize;
    let line = line.min(p.line_count() - 1);
    let y = (line as f32 + 0.5) * p.line_height();
    p.index_at(x - shift(p, line, width, mirrored), y)
}

impl Editor {
    /// Caret and remembered column after moving by lines. None for other
    /// commands and single-line fields.
    pub(super) fn vertical(
        &self,
        s: &str,
        command: &Edit<'_>,
        extend: bool,
        mirrored: bool,
    ) -> Option<(usize, Option<f32>)> {
        let area = self.area.as_deref()?;
        let layout = area.fresh().filter(|_| self.composition.is_empty());
        let page = layout.map_or(10, |p| ((area.view / p.line_height()) as usize).max(2) - 1);
        let (down, by) = match command {
            Edit::Up => (false, 1),
            Edit::Down => (true, 1),
            Edit::PageUp => (false, page),
            Edit::PageDown => (true, page),
            _ => return None,
        };
        let selection = self.selection();
        let from = match (extend || selection.is_empty(), down) {
            (true, _) => self.caret,
            (false, true) => selection.end,
            (false, false) => selection.start,
        };
        let Some(p) = layout else {
            // Edited again before a layout. Go by line breaks this once.
            return Some((by_breaks(s, from, down, by), area.column));
        };
        let line = p.line_at(from);
        let width = area.params.1;
        let x = area.column.unwrap_or_else(|| {
            let caret = p.caret(from).0;
            caret + shift(p, line, width, mirrored)
        });
        let last = p.line_count() - 1;
        let caret = if down && line == last {
            s.len()
        } else if !down && line == 0 {
            0
        } else {
            let to = if down {
                (line + by).min(last)
            } else {
                line.saturating_sub(by)
            };
            let y = (to as f32 + 0.5) * p.line_height();
            boundary(s, index_at(p, x, y, width, mirrored))
        };
        Some((caret, Some(x)))
    }
    /// Start or end of the visual line with the caret.
    pub(super) fn line_edge(&self, s: &str, end: bool) -> usize {
        let layout = self.area.as_deref().and_then(Area::fresh);
        let caret = self.caret;
        let Some(p) = layout.filter(|_| self.composition.is_empty()) else {
            return if end {
                line_end(s, caret)
            } else {
                line_start(s, caret)
            };
        };
        let line = p.line_at(caret);
        let Some(found) = p.line(line) else {
            return caret;
        };
        if !end {
            return boundary(s, found.range.start);
        }
        let next = p.line(line + 1).map(|l| l.range.start);
        if next != Some(found.range.end) || found.range.is_empty() {
            return found.range.end;
        }
        // The end of a wrapped line would show the caret on the next one.
        let inside = s[..found.range.end].char_indices().next_back();
        let (mut at, _) = inside.unwrap_or_default();
        while boundary(s, at) != at && at > found.range.start {
            at = s[..at].char_indices().next_back().map_or(0, |c| c.0);
        }
        at.max(caret)
    }
}
fn by_breaks(s: &str, from: usize, down: bool, by: usize) -> usize {
    let mut start = line_start(s, from);
    let column = s[start..from].chars().count();
    for _ in 0..by {
        if down {
            let end = line_end(s, from.max(start));
            if end == s.len() {
                return end;
            }
            start = boundary(s, end + 1);
            if start >= line_end(s, start) && start == s.len() {
                break;
            }
        } else if start == 0 {
            return 0;
        } else {
            let mut before = s[..start].char_indices().next_back().map_or(0, |c| c.0);
            if s[..start].ends_with("\r\n") {
                before -= 1;
            }
            start = line_start(s, before);
        }
    }
    let line = &s[start..line_end(s, start)];
    let inside = line.char_indices().nth(column).map_or(line.len(), |c| c.0);
    boundary(s, start + inside)
}

/// Positions of characters for assistive technology.
pub(super) struct Geometry {
    key: Key,
    /// Scroll position of a single line.
    x: f32,
    /// Runs of each line, from the first one that is told.
    lines: Vec<Option<Arc<[CharacterRun]>>>,
}
#[derive(PartialEq)]
struct Key {
    size: (f32, f32),
    font: f32,
    masked: bool,
    mirrored: bool,
    /// Caret of a focused single-line field.
    caret: Option<usize>,
    lines: Range<usize>,
}
/// Part of a line in one direction.
pub(super) struct Run {
    pub range: Range<usize>,
    pub lengths: Vec<u8>,
    pub line: usize,
    pub place: Option<Place>,
}
pub(super) struct Place {
    /// Physical pixels in the window.
    pub rect: Rect,
    pub rtl: bool,
    pub positions: Vec<f32>,
    pub widths: Vec<f32>,
}
/// Part of all lines around the one with the caret. It changes rarely while
/// the caret moves.
fn told(count: usize, caret: usize) -> Range<usize> {
    if count <= 3 * CHUNK {
        return 0..count;
    }
    let first = (caret / CHUNK).saturating_sub(1) * CHUNK;
    first..count.min(first + 3 * CHUNK)
}

impl Ui {
    /// Text field with several lines, at most one MiB unless
    /// [`set_max_len`](Self::set_max_len) allows less. Long lines wrap, and
    /// [`Edit::Up`] and the like move between them. None when the text is too
    /// long or has control characters other than tabs and line breaks.
    ///
    /// ```
    /// # use nativyra_ui::*;
    /// # let mut ui = Ui::default();
    /// let notes = ui.text_area("First\nSecond").unwrap();
    /// ui.set_name(notes, "Notes");
    /// ui.set_bounds(notes, Rect::new(0., 0., 200., 100.));
    /// ui.input(Input::Focus(notes));
    /// ui.edit(Edit::Up, false);
    /// ui.edit(Edit::End, false);
    /// ui.edit(Edit::Insert("!"), false);
    /// assert_eq!(ui.text(notes), Some("First!\nSecond"));
    /// ```
    pub fn text_area(&mut self, value: &str) -> Option<Id> {
        let mut editor = Editor::new(value.len());
        editor.limit = LIMIT;
        editor.area = Some(Box::new(Area {
            framed: true,
            stale: true,
            ..Default::default()
        }));
        if !editor.accepts(value) {
            return None;
        }
        let slot = self.insert(value.to_owned(), widget::TEXT, Align::Start);
        self.controls.content_mut(slot).editor = Some(Box::new(editor));
        self.controls.node_mut(slot).target = true;
        let id = self.id(slot);
        self.fields.push(id);
        Some(id)
    }
    /// Text for reading that wraps and may have several styles. It can be
    /// selected and copied. In a layout it is as high as its lines. Replace
    /// the text with [`set_text`](Self::set_text). None like for a
    /// [`text_area`](Self::text_area).
    ///
    /// ```
    /// # use nativyra_ui::*;
    /// # let mut ui = Ui::default();
    /// let bold = Span { bold: true, ..Span::new(0..5) };
    /// let blue = Span { paint: Some(Paint::ACCENT), ..Span::new(6..11) };
    /// let text = ui.rich_text("Hello world, this wraps.", vec![bold, blue]).unwrap();
    /// ```
    pub fn rich_text(&mut self, text: &str, spans: Vec<Span>) -> Option<Id> {
        let id = self.text_area(text)?;
        let slot = self.slot(id)?;
        self.controls.node_mut(slot).tab_stop = spans.iter().any(|s| s.link.is_some());
        let editor = self.controls.content_mut(slot).editor.as_mut()?;
        editor.read_only = true;
        editor.move_to_start();
        if let Some(area) = &mut editor.area {
            area.framed = false;
            area.spans = spans;
        }
        Some(id)
    }
    /// Styles of a rich text or text area. Ranges do not follow edits, so set
    /// them again after [`Event::Edited`].
    pub fn set_spans(&mut self, id: Id, spans: Vec<Span>) -> bool {
        let Some(area) = self.area_mut(id).filter(|a| a.spans != spans) else {
            return false;
        };
        let links = spans.iter().any(|s| s.link.is_some());
        let framed = area.framed;
        area.spans = spans;
        if !framed && let Some(slot) = self.slot(id) {
            self.controls.node_mut(slot).tab_stop = links;
        }
        self.mark(id);
        self.resized(id);
        true
    }
    /// Let a text area in a layout be as high as its text, from the first to
    /// the last of these numbers of lines. Returns false for other controls
    /// and an empty range.
    ///
    /// ```
    /// # use nativyra_ui::*;
    /// # let mut ui = Ui::default();
    /// let message = ui.text_area("").unwrap();
    /// ui.set_lines(message, 1..=8);
    /// ui.set_submits(message, true);
    /// ```
    pub fn set_lines(&mut self, id: Id, lines: RangeInclusive<usize>) -> bool {
        let Some(area) = self.area_mut(id).filter(|a| a.framed) else {
            return false;
        };
        if lines.is_empty() || *lines.start() == 0 {
            return false;
        }
        area.lines = Some(lines.into_inner());
        self.resized(id);
        true
    }
    /// Report [`Event::Submitted`] when Enter is pressed in a text area. Shift
    /// and Enter still break the line. Returns false for other controls.
    pub fn set_submits(&mut self, id: Id, submits: bool) -> bool {
        let area = self.area_mut(id).filter(|a| a.framed);
        area.map(|a| a.submits = submits).is_some()
    }
    /// Whether Enter submits the focused field instead of breaking the line.
    pub fn submits(&self) -> bool {
        let area = self.editing().and_then(|id| self.area(id));
        area.is_some_and(|a| a.submits)
    }
    /// For hosts: call when Enter is pressed without Shift. Returns false when
    /// the key breaks the line in the focused field.
    pub fn submit(&mut self) -> bool {
        let Some(id) = self.editing().filter(|_| self.submits()) else {
            return false;
        };
        self.events.push(Event::Submitted(id));
        true
    }

    /// Link of a text at a window position.
    fn link_at(&self, id: Id, x: f32, y: f32) -> Option<Arc<str>> {
        let area = self.area(id).filter(|a| !a.framed)?;
        let (p, s) = (area.fresh()?, area.scale);
        let r = self.text_area_room(self.slot(id)?, s);
        let (x, y) = (x * s - r.x, y * s - r.y);
        let lines = p.lines_between(y, y + 1.);
        let hit = |span: &&Span| {
            let places = p.selection(span.range.clone(), lines.clone());
            places.iter().any(|place| {
                let line = (place.y / p.line_height()).round() as usize;
                let left = place.x + shift(p, line, area.params.1, self.mirrored());
                (left..left + place.w).contains(&x)
            })
        };
        let links = area.spans.iter().filter(|s| s.link.is_some());
        links.rev().find(hit)?.link.clone()
    }
    pub(super) fn over_link(&self, id: Id) -> bool {
        let at = self.pointer.and_then(|(x, y)| self.link_at(id, x, y));
        at.is_some()
    }
    /// Remember the link under a press. A release on it follows the link,
    /// unless text was selected in between.
    pub(super) fn arm_link(&mut self, id: Id) {
        let at = self.pointer;
        let link = at.and_then(|(x, y)| self.link_at(id, x, y));
        if let Some(area) = self.area_mut(id) {
            area.pressed_at = at.filter(|_| link.is_some());
            area.armed = link;
        }
    }
    /// Whether a drag from a link is so short that it is still a click. A hand
    /// is never quite still, and letters can be narrow.
    pub(super) fn holds_link(&mut self, id: Id) -> bool {
        let at = self.pointer;
        let Some(area) = self.area_mut(id) else {
            return false;
        };
        let near = |((x, y), (a, b)): ((f32, f32), (f32, f32))| (x - a).hypot(y - b) < 4.;
        let held = area.pressed_at.zip(at).is_some_and(near);
        if !held {
            area.pressed_at = None;
        }
        held
    }
    pub(super) fn release_link(&mut self, id: Id, over: bool) {
        let Some(armed) = self.area_mut(id).and_then(|a| a.armed.take()) else {
            return;
        };
        let at = self.pointer.and_then(|(x, y)| self.link_at(id, x, y));
        let editor = self.control(id).editor.as_deref();
        if over && at.as_ref() == Some(&armed) && editor.is_some_and(|e| e.selection().is_empty()) {
            self.events.push(Event::Followed { id, link: armed });
        }
    }
    /// The Enter key on a selected link.
    pub(super) fn follow_selected(&mut self, id: Id) -> bool {
        let Some(editor) = self.control(id).editor.as_deref() else {
            return false;
        };
        let Some(area) = editor.area.as_deref().filter(|a| !a.framed) else {
            return false;
        };
        let at = editor.selection();
        let inside =
            |s: &&Span| s.link.is_some() && s.range.start <= at.start && at.end <= s.range.end;
        let Some(link) = area.spans.iter().find(inside).and_then(|s| s.link.clone()) else {
            return false;
        };
        self.events.push(Event::Followed { id, link });
        true
    }
    /// Select the next link of a text with the Tab key. `enter` starts at the
    /// first one, or the last one in reverse. Returns false behind the last.
    pub(super) fn step_link(&mut self, id: Id, reverse: bool, enter: bool) -> bool {
        let Some(editor) = self.control(id).editor.as_deref() else {
            return false;
        };
        let Some(area) = editor.area.as_deref().filter(|a| !a.framed) else {
            return false;
        };
        let at = editor.selection();
        let links = area.spans.iter().filter(|s| s.link.is_some());
        let mut links: Vec<_> = links.map(|s| s.range.clone()).collect();
        links.sort_unstable_by_key(|r| r.start);
        let next = if reverse {
            links.iter().rfind(|r| enter || r.end <= at.start)
        } else {
            links.iter().find(|r| enter || r.start >= at.end)
        };
        let Some(next) = next.cloned() else {
            return false;
        };
        self.select_shown(id, next.start, next.end);
        true
    }
    pub(super) fn area(&self, id: Id) -> Option<&Area> {
        let c = self.controls.content(self.slot(id)?);
        c.editor.as_deref()?.area.as_deref()
    }
    pub(super) fn area_mut(&mut self, id: Id) -> Option<&mut Area> {
        self.control_mut(id)?
            .editor
            .as_deref_mut()?
            .area
            .as_deref_mut()
    }
    /// Whether a control is a text field with several lines.
    pub fn is_text_area(&self, id: Id) -> bool {
        self.area(id).is_some_and(|a| a.framed)
    }

    /// Place of the text inside a control, in physical pixels.
    pub(super) fn area_room(&self, r: Rect, framed: bool, scale: f32) -> Rect {
        if !framed {
            return r;
        }
        let (x, y) = ((8. * scale).min(r.w * 0.1), 4. * scale);
        let bar = (BAR * scale).min(r.w * 0.3);
        let left = if self.mirrored() { r.x + bar } else { r.x + x };
        Rect::new(left, r.y + y, r.w - x - bar, r.h - 2. * y)
    }
    fn styled(&self, id: Id, spans: &[Span]) -> Vec<Styled> {
        if spans.is_empty() {
            return Vec::new();
        }
        let theme = self.theme_for(id).unwrap_or(self.theme);
        let styled = |s: &Span| Styled {
            range: s.range.clone(),
            color: s.paint.map(|p| p.resolve(&theme)),
            bold: s.bold,
            italic: s.italic,
            underline: s.underline,
            strikethrough: s.strikethrough,
            monospace: s.monospace,
        };
        spans.iter().map(styled).collect()
    }
    pub(super) fn measure_area(
        &self,
        slot: Slot,
        area: &Area,
        limit: Option<f32>,
        text: &mut Text,
        scale: f32,
    ) -> (f32, f32) {
        let c = self.controls.content(slot);
        let size = self.font(c) * scale;
        if area.framed {
            let line = (size * 1.4).ceil() / scale;
            let width = limit.map_or(arrange::FIELD * 1.5, |l| {
                l.clamp(arrange::NARROW, arrange::FIELD * 1.5)
            });
            if let (Some((least, most)), Some(e)) = (area.lines, &c.editor) {
                let whole = Rect::new(0., 0., limit.unwrap_or(width) * scale, 1e6);
                let room = self.area_room(whole, true, scale).w;
                let spans = self.styled(self.id(slot), &area.spans);
                let p = text.rich_paragraph(&e.displayed(&c.text), &spans, size, room);
                let lines = p.line_count().clamp(least, most) as f32;
                let height = (lines * p.line_height()).ceil() / scale + 8.;
                return (width, height);
            }
            return (width, 5. * line + 8.);
        }
        let spans = self.styled(self.id(slot), &area.spans);
        let width = limit.map_or(f32::INFINITY, |l| l * scale);
        let p = text.rich_paragraph(&c.text, &spans, size, width);
        // One more pixel keeps rounding from wrapping the last word.
        let natural = (p.width().ceil() + 2.) / scale;
        let width = limit.map_or(natural, |l| l.min(natural));
        (width, (p.height() / scale * scale).ceil() / scale)
    }

    /// Bring layouts of text up to date, once per frame.
    pub(super) fn settle_text(&mut self, text: &mut Text, v: Viewport) {
        if self.fields.is_empty() {
            return;
        }
        let listening = self.semantics.listening();
        for id in std::mem::take(&mut self.fields) {
            let Some(slot) = self.slot(id) else { continue };
            self.fields.push(id);
            if self.controls.node(slot).rect.valid() {
                self.refresh_area(slot, text, v.scale());
                if listening {
                    self.locate_characters(slot, text, v.scale());
                }
            }
        }
    }
    /// The font changed.
    pub(super) fn reshape_text(&mut self) {
        for id in self.fields.clone() {
            if let Some(e) = self.control_mut(id).and_then(|c| c.editor.as_mut()) {
                e.touch_text();
            }
        }
    }
    pub(super) fn refresh_area(&mut self, slot: Slot, text: &mut Text, scale: f32) {
        let c = self.controls.content(slot);
        let Some(e) = c.editor.as_deref() else { return };
        let Some(area) = e.area.as_deref() else {
            return;
        };
        let id = self.id(slot);
        let r = self.text_area_room(slot, scale);
        let spans = self.styled(id, &area.spans);
        let params = (self.font(c) * scale, r.w, spans);
        let same = !area.stale && area.layout.is_some() && area.params == params;
        if same && (area.view, area.scale) == (r.h, scale) && !area.reveal {
            return;
        }
        let p = match &area.layout {
            Some(p) if same => p.clone(),
            _ => text.rich_paragraph(&e.displayed(&c.text), &params.2, params.0, params.1),
        };
        let caret = p.caret(e.displayed_caret()).1;
        let framed = area.framed;
        let Some(area) = self.area_mut(id) else {
            return;
        };
        let old = area.offset;
        (area.layout, area.params, area.stale) = (Some(p.clone()), params, false);
        (area.view, area.scale) = (r.h, scale);
        if std::mem::take(&mut area.reveal) && framed {
            let bottom = f64::from(caret + p.line_height() - r.h) / f64::from(scale);
            let top = f64::from(caret) / f64::from(scale);
            area.offset = area.offset.max(bottom).min(top);
        }
        area.offset = area.offset.clamp(0., area.limit());
        if !same || area.offset != old {
            if !same && let Some(e) = self.control_mut(id).and_then(|c| c.editor.as_mut()) {
                e.geometry = None;
            }
            self.mark(id);
            self.touch(slot, Stale::Own);
        }
    }
    fn locate_characters(&mut self, slot: Slot, text: &mut Text, scale: f32) {
        let c = self.controls.content(slot);
        let Some(e) = c.editor.as_deref() else { return };
        if !e.composition.is_empty() {
            return;
        }
        let r = self.text_area_room(slot, scale);
        let mirrored = self.mirrored();
        let focused = self.focus == Some(self.id(slot));
        let mut key = Key {
            size: (r.w, r.h),
            font: self.font(c) * scale,
            masked: e.masked,
            mirrored,
            caret: None,
            lines: 0..1,
        };
        let layout = e.area.as_deref().and_then(Area::fresh);
        if let Some(p) = layout {
            key.lines = told(p.line_count(), p.line_at(e.caret));
        } else {
            key.caret = focused.then_some(e.caret);
        }
        if e.geometry.as_ref().is_some_and(|g| g.key == key) {
            return;
        }
        let (mut x, mut lines) = (0., Vec::new());
        if let Some(p) = layout {
            for line in key.lines.clone() {
                let Some(found) = p.line(line) else { break };
                let lengths = edit::characters(&c.text[found.range]);
                lines.push(text.paragraph_character_runs(p, line, &lengths));
            }
        } else {
            let shown = e.shown(&c.text);
            let caret = if focused {
                e.shown_selection(&c.text).1
            } else {
                0
            };
            let size = key.font.min(r.h / 1.4);
            x = edit::scrolled(text, &shown, size, caret, r.w, mirrored);
            lines.push(text.character_runs(&shown, size, &edit::characters(&shown)));
        }
        let geometry = Some(Geometry { key, x, lines });
        if let Some(e) = &mut self.controls.content_mut(slot).editor {
            e.geometry = geometry;
        }
        self.touch(slot, Stale::Own);
    }
    /// Runs of a field in reading order, and whether they are the whole text.
    pub(super) fn text_layout(&self, slot: Slot, shown: &str, scale: f32) -> (Vec<Run>, bool) {
        let c = self.controls.content(slot);
        let Some(e) = c.editor.as_deref() else {
            return (Vec::new(), true);
        };
        let r = self.text_area_room(slot, scale);
        let geometry = e.geometry.as_ref().filter(|_| e.composition.is_empty());
        let mut out = Vec::new();
        let Some(area) = e.area.as_deref() else {
            let runs = geometry.and_then(|g| g.lines.first()?.as_deref());
            let at = (r.x - geometry.map_or(0., |g| g.x), r.y, r.h);
            line_runs(&mut out, shown, 0..shown.len(), 0, 0, runs, at);
            return (out, true);
        };
        // Lines without the break behind them, and where that ends.
        let mut lines: Vec<(usize, Range<usize>, usize)> = Vec::new();
        let layout = area.fresh().filter(|_| e.composition.is_empty());
        let whole;
        if let Some(p) = layout {
            let told = told(p.line_count(), p.line_at(e.caret));
            whole = told.len() == p.line_count();
            for n in told {
                let Some(line) = p.line(n) else { break };
                let next = p.line(n + 1).map_or(shown.len(), |l| l.range.start);
                lines.push((n, line.range, next));
            }
        } else {
            let count = shown.matches(line_break).count() + 1;
            let before = shown[..e.caret].matches(line_break).count();
            let told = told(count, before);
            whole = told.len() == count;
            let mut start = 0;
            for n in 0..told.end {
                let end = line_end(shown, start);
                let next = boundary(shown, (end + 1).min(shown.len()));
                if n >= told.start {
                    lines.push((n, start..end, next));
                }
                if end == shown.len() {
                    break;
                }
                start = next;
            }
        }
        let offset = (area.offset as f32 * scale).round();
        for (n, range, next) in lines {
            let runs = geometry.and_then(|g| {
                let i = n.checked_sub(g.key.lines.start)?;
                g.lines.get(i)?.as_deref()
            });
            let mut at = (r.x, r.y, 0.);
            if let Some(p) = layout {
                at.0 += shift(p, n, area.params.1, self.mirrored());
                at.1 += n as f32 * p.line_height() - offset;
                at.2 = p.line_height();
            }
            line_runs(&mut out, shown, range, next, n, runs, at);
        }
        (out, whole)
    }

    pub(super) fn click_area(
        &mut self,
        slot: Slot,
        text: &mut Text,
        scale: f32,
        x: f32,
    ) -> Option<usize> {
        self.refresh_area(slot, text, scale);
        let r = self.text_area_room(slot, scale);
        let y = self.pointer.map_or(0., |p| p.1) * scale;
        let c = self.controls.content(slot);
        let area = c.editor.as_deref()?.area.as_deref()?;
        let p = area.fresh()?;
        let offset = (area.offset as f32 * scale).round();
        let y = y - r.y + offset;
        let found = index_at(p, x * scale - r.x, y, area.params.1, self.mirrored());
        Some(boundary(&c.text, found))
    }
    /// Caret in logical window coordinates.
    pub(super) fn area_caret(&self, id: Id) -> Option<Rect> {
        let slot = self.slot(id)?;
        let e = self.controls.content(slot).editor.as_deref()?;
        let area = e.area.as_deref()?;
        let p = area.fresh()?;
        let s = area.scale;
        let r = self.text_area_room(slot, s);
        let caret = e.displayed_caret();
        let (x, y) = p.caret(caret);
        let x = x + shift(p, p.line_at(caret), area.params.1, self.mirrored());
        let y = y - area.offset as f32 * s;
        let caret = Rect::new(r.x + x, r.y + y, s.max(1.), p.line_height());
        caret.scale(1. / s).intersect(self.clip(slot)?)
    }

    pub(super) fn area_offset(&self, id: Id) -> Option<f64> {
        self.area(id).filter(|a| a.framed).map(|a| a.offset)
    }
    pub(super) fn area_limit(&self, id: Id) -> f64 {
        self.area(id).map_or(0., Area::limit)
    }
    pub(super) fn scroll_area_to(&mut self, id: Id, offset: f64) -> bool {
        let Some(area) = self.area_mut(id) else {
            return false;
        };
        let offset = offset.clamp(0., area.limit());
        if !area.framed || area.offset == offset || offset.is_nan() {
            return false;
        }
        area.offset = offset;
        // Scrolling away from the caret is allowed.
        area.reveal = false;
        self.changed(id);
        true
    }
    /// Place and size of the thumb along the bar, in logical pixels.
    fn thumb(&self, id: Id) -> Option<(f32, f32, f32)> {
        let area = self.area(id).filter(|a| a.framed)?;
        let track = self.bounds(id)?.h - 4.;
        let (limit, view) = (area.limit() as f32, area.view / area.scale);
        if limit <= 0.5 || track <= 0. {
            return None;
        }
        let size = (track * view / (view + limit)).max(20.).min(track);
        let y = 2. + (track - size) * area.offset as f32 / limit;
        Some((y, size, track - size))
    }
    /// Pointer input on the scroll bar. None when the press is not for it.
    pub(super) fn drag_area(&mut self, id: Id, start: bool) -> Option<bool> {
        let (x, y) = self.pointer?;
        let r = self.bounds(id)?;
        if !self.is_text_area(id) {
            return None;
        }
        let strip = self.inside(r, Rect::new(r.w - BAR, 0., BAR, r.h));
        if start && strip.contains(x, y) {
            let mut offset = self.area_offset(id)?;
            let mut moved = false;
            if let Some((top, size, way)) = self.thumb(id)
                && !(top..top + size).contains(&(y - r.y))
            {
                // A press beside the thumb brings its middle there.
                let part = (y - r.y - 2. - size * 0.5) / way.max(1.);
                moved = self.scroll_area_to(id, f64::from(part) * self.area_limit(id));
                offset = self.area_offset(id)?;
            }
            self.area_mut(id)?.grab = Some((y, offset));
            return Some(moved);
        }
        let (from, offset) = self.area(id)?.grab?;
        let way = self.thumb(id).map_or(0., |t| t.2);
        if way <= 0. {
            return Some(false);
        }
        let by = f64::from((y - from) / way) * self.area_limit(id);
        Some(self.scroll_area_to(id, offset + by))
    }
    pub(super) fn dragging_bar(&self, id: Id) -> bool {
        self.area(id).is_some_and(|a| a.grab.is_some())
    }
    pub(super) fn release_text(&mut self, id: Id) {
        if let Some(area) = self.area_mut(id) {
            area.grab = None;
        }
    }

    pub(super) fn draw_area(
        &self,
        item: &Painted,
        t: &Theme,
        text: &mut Text,
        scene: &mut Scene,
        scale: f32,
    ) {
        let c = self.controls.content(item.slot);
        let id = self.id(item.slot);
        let Some(e) = c.editor.as_deref() else { return };
        let Some(area) = e.area.as_deref() else {
            return;
        };
        let r = self.text_area_room(item.slot, scale);
        let focused = self.focus == Some(id);
        if let Some((y, size, _)) = self.thumb(id) {
            let b = self.controls.node(item.slot).rect;
            let thumb = self.inside(b, Rect::new(b.w - 9., y, 6., size));
            let color = item.dim(Paint(Ink::Foreground, 90).resolve(t));
            scene.fill_clipped(thumb.scale(scale), 3. * scale, color, item.clip);
        }
        let Some(clip) = item.clip.intersect(r) else {
            return;
        };
        let spans = self.styled(id, &area.spans);
        let current = area.fresh();
        let p = match current {
            Some(p) if area.params == (self.font(c) * scale, r.w, spans.clone()) => p.clone(),
            // Drawn without a layout before.
            _ => text.rich_paragraph(&e.displayed(&c.text), &spans, self.font(c) * scale, r.w),
        };
        let (width, mirrored) = (r.w, self.mirrored());
        let top = (area.offset as f32 * scale).round();
        let line = |y: f32| (y / p.line_height()).round() as usize;
        let place = |x: f32, y: f32| {
            let x = r.x + x + shift(&p, line(y), width, mirrored);
            (x, r.y + y - top)
        };
        let visible = p.lines_between(clip.y - r.y + top, clip.y + clip.h - r.y + top);
        for span in &area.spans {
            let Some(paint) = span.background else {
                continue;
            };
            let color = item.dim(paint.resolve(t));
            for rect in p.selection(span.range.clone(), visible.clone()) {
                let (x, y) = place(rect.x, rect.y);
                let r = Rect::new(
                    x - scale,
                    y + scale,
                    rect.w + 2. * scale,
                    rect.h - 2. * scale,
                );
                scene.fill_clipped(r, 3. * scale, color, clip);
            }
        }
        let (caret, range) = (e.displayed_caret(), e.highlighted());
        if focused {
            let mut tint = rgb(t.accent);
            tint[3] = 90;
            for rect in p.selection(range, visible.clone()) {
                let (x, y) = place(rect.x, rect.y);
                let (y, h) = if e.composition.is_empty() {
                    (y, rect.h)
                } else {
                    (y + rect.h - 2., 2.)
                };
                scene.fill_clipped(Rect::new(x, y, rect.w, h), 0., tint, clip);
            }
        }
        if c.text.is_empty()
            && e.composition.is_empty()
            && let Some(hint) = &c.placeholder
        {
            let color = Paint(Ink::Foreground, 130).resolve(t);
            if let Some(image) = text.elided_label(hint, self.font(c) * scale, color, r.w) {
                let free = r.w - image.size().0 as f32;
                scene.blit(r.x + free * self.offset(Align::Start), r.y, image, clip);
            }
        }
        let color = item.dim(rgb(t.foreground));
        for (x, y, image) in text.paragraph_lines(&p, visible, color) {
            let (x, y) = place(x, y);
            scene.blit(x, y, image, clip);
        }
        if focused && area.framed && self.caret_hidden != Some(id) {
            let (x, y) = p.caret(caret);
            let x = x + shift(&p, p.line_at(caret), width, mirrored);
            let caret = Rect::new(r.x + x, r.y + y - top, scale.max(1.), p.line_height());
            scene.fill_clipped(caret, 0., rgb(t.foreground), clip);
        }
    }
}

/// Characters of one line. `next` is where the following one starts, behind a
/// line break or not. Without geometry the line is only cut into runs that
/// are short enough.
fn line_runs(
    out: &mut Vec<Run>,
    text: &str,
    range: Range<usize>,
    next: usize,
    line: usize,
    runs: Option<&[CharacterRun]>,
    (x, y, h): (f32, f32, f32),
) {
    let first = out.len();
    if let Some(runs) = runs {
        for run in runs {
            out.push(Run {
                range: range.start + run.range.start..range.start + run.range.end,
                lengths: run.lengths.to_vec(),
                line,
                place: Some(Place {
                    rect: Rect::new(x + run.x, y, run.width, h),
                    rtl: run.rtl,
                    positions: run.positions.to_vec(),
                    widths: run.widths.to_vec(),
                }),
            });
        }
        out[first..].sort_by_key(|r| r.range.start);
    } else {
        let lengths = edit::characters(&text[range.clone()]);
        let mut start = range.start;
        for part in lengths.chunks(255) {
            let end = start + part.iter().map(|&l| usize::from(l)).sum::<usize>();
            out.push(Run {
                range: start..end,
                lengths: part.to_vec(),
                line,
                place: None,
            });
            start = end;
        }
    }
    let ends = next > range.end;
    let full = out[first..].last().is_none_or(|r| r.lengths.len() >= 255);
    if out.len() == first || ends && full {
        // An empty line, or no room for the line break.
        let place = out[first..].last().and_then(|r| r.place.as_ref());
        let place = place.map(|p| Place {
            rect: Rect::new(if p.rtl { p.rect.x } else { p.rect.x + p.rect.w }, y, 0., h),
            rtl: p.rtl,
            positions: Vec::new(),
            widths: Vec::new(),
        });
        out.push(Run {
            range: range.end..range.end,
            lengths: Vec::new(),
            line,
            place,
        });
    }
    if ends && let Some(last) = out.last_mut() {
        last.lengths.push((next - range.end) as u8);
        last.range.end = next;
        if let Some(place) = &mut last.place {
            place.positions.push(place.rect.w);
            place.widths.push(0.);
        }
    }
}
