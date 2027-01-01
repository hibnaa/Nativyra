//! Theme-aware drawing inside a control, for rows with several columns,
//! charts and icons. Pieces are clipped to their control and never receive
//! input. The control's text stays its accessible name.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ink {
    Background,
    Foreground,
    Surface,
    Secondary,
    Accent,
    OnAccent,
    Focus,
    Rgb(u32),
}
/// A theme color with opacity, resolved when the frame is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Paint(pub Ink, pub u8);
impl Paint {
    pub const TEXT: Self = Self(Ink::Foreground, 255);
    pub const MUTED: Self = Self(Ink::Foreground, 165);
    pub const ACCENT: Self = Self(Ink::Accent, 255);
    pub fn resolve(self, t: &Theme) -> [u8; 4] {
        let mut c = rgb(match self.0 {
            Ink::Background => t.background,
            Ink::Foreground => t.foreground,
            Ink::Surface => t.surface,
            Ink::Secondary => t.secondary,
            Ink::Accent => t.accent,
            Ink::OnAccent => t.on_accent,
            Ink::Focus => t.focus,
            Ink::Rgb(v) => v,
        });
        c[3] = self.1;
        c
    }
}
/// Rectangles are relative to the control's top left corner, or the top right
/// one in a right-to-left interface.
#[derive(Clone, Debug, PartialEq)]
pub enum Piece {
    Fill {
        rect: Rect,
        radius: f32,
        paint: Paint,
    },
    /// One line, shortened with an ellipsis when it does not fit.
    Text {
        rect: Rect,
        text: String,
        size: f32,
        paint: Paint,
        align: Align,
        /// Byte ranges drawn on a tinted background.
        marks: Vec<(u32, u32)>,
    },
    /// Scaled to the rectangle. `tint` is for images made with
    /// [`Image::mask`].
    Image {
        rect: Rect,
        image: Picture,
        radius: f32,
        tint: Option<Paint>,
    },
    /// Line inside the edge.
    Border {
        rect: Rect,
        radius: f32,
        width: f32,
        paint: Paint,
    },
    Gradient {
        rect: Rect,
        radius: f32,
        gradient: Gradient,
    },
    /// Cut off at the control like every piece. [`Look::shadow`] is not.
    Shadow {
        rect: Rect,
        radius: f32,
        blur: f32,
        paint: Paint,
    },
    Line {
        from: (f32, f32),
        to: (f32, f32),
        width: f32,
        paint: Paint,
    },
    /// Closed automatically.
    Polygon {
        points: Vec<(f32, f32)>,
        paint: Paint,
    },
}
impl Piece {
    pub fn fill(rect: Rect, radius: f32, paint: Paint) -> Self {
        Self::Fill {
            rect,
            radius,
            paint,
        }
    }
    pub fn text(rect: Rect, text: impl Into<String>, size: f32, paint: Paint) -> Self {
        Self::Text {
            rect,
            text: text.into(),
            size,
            paint,
            align: Align::Start,
            marks: Vec::new(),
        }
    }
    pub fn image(rect: Rect, image: impl Into<Picture>) -> Self {
        Self::Image {
            rect,
            image: image.into(),
            radius: 0.,
            tint: None,
        }
    }
    pub fn border(rect: Rect, radius: f32, width: f32, paint: Paint) -> Self {
        Self::Border {
            rect,
            radius,
            width,
            paint,
        }
    }
    pub fn line(from: (f32, f32), to: (f32, f32), width: f32, paint: Paint) -> Self {
        Self::Line {
            from,
            to,
            width,
            paint,
        }
    }
    pub fn polygon(points: impl Into<Vec<(f32, f32)>>, paint: Paint) -> Self {
        Self::Polygon {
            points: points.into(),
            paint,
        }
    }
    pub fn aligned(mut self, to: Align) -> Self {
        if let Self::Text { align, .. } = &mut self {
            *align = to;
        }
        self
    }
    pub fn marked(mut self, ranges: impl Into<Vec<(u32, u32)>>) -> Self {
        if let Self::Text { marks, .. } = &mut self {
            *marks = ranges.into();
        }
        self
    }
}

/// Accessible meaning of a control beyond label, button and text field.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub enum Kind {
    Heading,
    Tab {
        selected: bool,
    },
    Row {
        selected: bool,
    },
    /// Group of menu items.
    Menu,
    MenuItem,
    /// Menu item with a submenu, which may be open.
    Submenu(bool),
    /// Group of [`Kind::ListOption`]s.
    ListBox,
    ListOption {
        selected: bool,
    },
    Dialog,
    Tooltip,
    /// Group without a meaning, left out for assistive technology.
    Plain,
    /// Menu item that is checked or can be.
    MenuCheck(bool),
    /// Line between groups of items.
    Separator,
    /// Group of rows in a list.
    List,
    /// Group of column headers and [`Kind::TableRows`].
    Table {
        rows: usize,
        columns: usize,
    },
    TableRows,
    /// Sorted ascending with false and descending with true.
    ColumnHeader {
        sorted: Option<bool>,
    },
    Toggle(bool),
    /// Fraction from zero to one.
    Progress(f64),
    ScrollBar(f64),
    Image,
}
impl Kind {
    /// Items of menus and combo box lists.
    pub(super) fn in_popup(self) -> bool {
        matches!(
            self,
            Self::MenuItem | Self::MenuCheck(_) | Self::Submenu(_) | Self::ListOption { .. }
        )
    }
}
/// What happens to a line that is wider than its control.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Overflow {
    /// Keep the size and end in an ellipsis.
    #[default]
    Elide,
    /// Set the text smaller, down to `minimum` logical pixels, and only then
    /// end in an ellipsis. For short values such as a calculator result.
    Fit { minimum: f32 },
}
impl Overflow {
    /// Smallest size that [`Ui::set_font`] shrinks to.
    pub const READABLE: f32 = 9.;
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cursor {
    Default,
    Hand,
    Text,
}

impl Ui {
    /// Replace the drawn content. Returns false when nothing changed. Pieces
    /// of a panel lie between its background and its children.
    pub fn set_pieces(&mut self, id: Id, pieces: Vec<Piece>) -> bool {
        let Some(c) = self.control_mut(id) else {
            return false;
        };
        if c.pieces == pieces {
            return false;
        }
        c.pieces = pieces;
        if c.cells.is_some() {
            // The cells of a table row are read from its pieces.
            self.changed(id);
        }
        self.mark(id);
        true
    }
    pub(super) fn pieces(&self, id: Id) -> &[Piece] {
        self.slot(id)
            .map_or(&[], |s| &self.controls.content(s).pieces)
    }
    pub fn set_kind(&mut self, id: Id, kind: Kind) {
        if let Some(c) = self.control_mut(id)
            && c.kind != Some(kind)
        {
            c.kind = Some(kind);
            self.changed(id);
        }
    }
    /// Text size, placement and whether long text ends in an ellipsis. Pass
    /// false to shrink it first, but never below [`Overflow::READABLE`].
    pub fn set_font(&mut self, id: Id, size: f32, align: Align, elide: bool) {
        let overflow = if elide {
            Overflow::Elide
        } else {
            let minimum = Overflow::READABLE;
            Overflow::Fit { minimum }
        };
        if let Some(c) = self.control_mut(id)
            && (c.size, c.align, c.overflow) != (size, align, overflow)
        {
            (c.size, c.align, c.overflow) = (size, align, overflow);
            self.mark(id);
            self.resized(id);
        }
    }
    /// Choose how a label or button treats text that is too wide.
    pub fn set_overflow(&mut self, id: Id, overflow: Overflow) {
        if let Some(c) = self.control_mut(id)
            && c.overflow != overflow
        {
            c.overflow = overflow;
            self.mark(id);
            self.resized(id);
        }
    }
    /// Leave a control out of Tab navigation, for example list rows that are
    /// reached with arrow keys. Pointer and accessibility focus still work.
    pub fn set_tab_stop(&mut self, id: Id, stop: bool) {
        if let Some(slot) = self.slot(id) {
            self.controls.node_mut(slot).tab_stop = stop
        }
    }
    /// A group with a background that keeps pointer input from reaching
    /// controls behind it.
    pub fn panel(&mut self, bounds: Rect, paint: Paint, radius: f32) -> Id {
        let id = self.group(bounds);
        if let Some(slot) = self.slot(id) {
            self.controls.content_mut(slot).panel = Some((paint, radius));
            self.controls.node_mut(slot).panel = true;
        }
        self.mark(id);
        id
    }
    /// Restrict all input to one group until it is removed or cleared.
    pub fn set_modal(&mut self, group: Option<Id>) -> bool {
        if group.is_some_and(|g| !self.is_group(g)) {
            return false;
        }
        self.modal.set_fixed(group);
        self.modal_changed();
        true
    }
    pub(super) fn modal_changed(&mut self) {
        // Every control outside the group gains or loses its actions.
        self.semantics.restart();
        // Both change how a control looks, so its old pixels are stale.
        for id in [self.hover.take(), self.pressed.take()]
            .into_iter()
            .flatten()
        {
            self.mark(id);
        }
        if let Some(old) = self.focus
            && !self.interactive(old)
        {
            // Also drop a composition, which would reappear on refocus.
            if let Some(e) = self.control_mut(old).and_then(|c| c.editor.as_mut()) {
                e.cancel();
            }
            self.changed(old);
            self.focus = None;
        }
    }
    pub fn modal(&self) -> Option<Id> {
        self.modal.groups().first().copied()
    }
    /// Number of items in a list or menu, which may exist only in part.
    pub(super) fn set_size_of_set(&mut self, group: Id, size: usize) {
        let Some(slot) = self.slot(group) else { return };
        let c = self.controls.content_mut(slot);
        if c.set_size.replace(size) != Some(size) {
            self.touch(slot, Stale::Own);
        }
    }
    pub(super) fn set_position_in_set(&mut self, id: Id, position: usize) {
        let Some(slot) = self.slot(id) else { return };
        let c = self.controls.content_mut(slot);
        if c.set_position.replace(position) != Some(position) {
            self.touch(slot, Stale::Own);
        }
    }
    pub(super) fn is_group(&self, id: Id) -> bool {
        self.slot(id).is_some_and(|s| self.controls.node(s).group)
    }
    pub(super) fn reachable(&self, slot: Slot) -> bool {
        self.modal.is_none()
            || self
                .controls
                .path(slot)
                .any(|s| self.modal.holds(self.id(s)))
    }
    /// Last pointer position in logical window coordinates.
    pub fn pointer(&self) -> Option<(f32, f32)> {
        self.pointer
    }
    /// The control that captured the primary button.
    pub fn pressed(&self) -> Option<Id> {
        self.pressed
    }
    pub fn bounds(&self, id: Id) -> Option<Rect> {
        self.slot(id).map(|s| self.controls.node(s).rect)
    }
    pub fn cursor(&self) -> Cursor {
        let Some(c) = self.hover.map(|id| self.control(id)) else {
            return Cursor::Default;
        };
        if self.hover.is_some_and(|id| self.over_link(id)) {
            Cursor::Hand
        } else if c.editor.is_some() {
            Cursor::Text
        } else if matches!(c.kind, Some(Kind::Row { .. } | Kind::ScrollBar(_)))
            || matches!(c.widget.as_deref(), Some(widget::Widget::Rows { .. }))
            || matches!(
                c.widget.as_deref(),
                Some(widget::Widget::Slider(_) | widget::Widget::Splitter { .. })
            )
        {
            Cursor::Default
        } else {
            Cursor::Hand
        }
    }
    /// Ask the host to place text on the clipboard.
    pub fn copy(&mut self, text: impl Into<String>) {
        self.copied = Some(text.into());
    }
    /// For hosts: the latest clipboard request, delivered once.
    pub fn take_copy(&mut self) -> Option<String> {
        self.copied.take()
    }

    /// Part of the free space that lies left of a text.
    pub(super) fn offset(&self, align: Align) -> f32 {
        match align {
            Align::Center => 0.5,
            Align::Start if self.mirrored() => 1.,
            Align::End if self.mirrored() => 0.,
            Align::Start => 0.,
            Align::End => 1.,
        }
    }
    /// Window rectangle of a part of a control.
    pub(super) fn inside(&self, control: Rect, part: Rect) -> Rect {
        let x = if self.mirrored() {
            control.w - part.x - part.w
        } else {
            part.x
        };
        Rect::new(control.x + x, control.y + part.y, part.w, part.h)
    }
    pub(super) fn draw_pieces(
        &self,
        item: &Painted,
        theme: &Theme,
        text: &mut Text,
        scene: &mut Scene,
        scale: f32,
    ) {
        let c = self.controls.content(item.slot);
        let bounds = self.controls.node(item.slot).rect;
        let place = |r: Rect| self.inside(bounds, r).scale(scale);
        let fade = |color| item.dim(color);
        // Cells of a table are cut off one by one.
        let mut parts = c.cells.iter().flat_map(|c| &c.clips).peekable();
        let mut cut = (u32::MAX, item.clip);
        if parts.peek().is_some() {
            cut.0 = 0;
        }
        for (i, piece) in (0u32..).zip(&c.pieces) {
            while i >= cut.0 {
                let Some(&(end, r)) = parts.next() else { break };
                cut = (end, place(r).intersect(item.clip).unwrap_or_default());
            }
            let clip = cut.1;
            if !clip.valid() {
                continue;
            }
            match piece {
                Piece::Fill {
                    rect,
                    radius,
                    paint,
                } => {
                    let color = fade(paint.resolve(theme));
                    scene.fill_clipped(place(*rect), radius * scale, color, clip)
                }
                Piece::Text {
                    rect,
                    text: line,
                    size,
                    paint,
                    align,
                    marks,
                } => {
                    let r = place(*rect);
                    let Some(clip) = clip.intersect(r) else {
                        continue;
                    };
                    let size = size * scale;
                    let mut tint = rgb(theme.accent);
                    tint[3] = 80;
                    if !marks.is_empty() {
                        for (x, w) in text.spans(line, size, marks).iter() {
                            let mark = Rect::new(r.x + x, r.y, *w, r.h);
                            scene.fill_clipped(mark, 2. * scale, tint, clip);
                        }
                    }
                    let color = fade(paint.resolve(theme));
                    let Some(image) = text.line(line, size, color, r.w) else {
                        continue;
                    };
                    let (w, h) = image.size();
                    scene.blit(
                        r.x + (r.w - w as f32) * self.offset(*align),
                        r.y + (r.h - h as f32) * 0.5,
                        image,
                        clip,
                    );
                }
                shape => {
                    let item = Painted { clip, ..*item };
                    self.draw_shape(&item, shape, theme, scene, scale)
                }
            }
        }
        if let Some(cells) = &c.cells {
            self.draw_marks(item, theme, scene, scale, &cells.marks);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use accesskit::Role;

    #[test]
    fn pieces_follow_theme_clip_and_damage() {
        let mut u = Ui::default();
        let v = Viewport::new(100, 40, 1.).unwrap();
        let id = u.button("Row", Style::Flat);
        u.set_bounds(id, Rect::new(10., 10., 50., 20.));
        u.take_damage(v);
        let fill = |paint| vec![Piece::fill(Rect::new(40., 0., 50., 20.), 0., paint)];
        assert!(u.set_pieces(id, fill(Paint::ACCENT)));
        assert!(!u.set_pieces(id, fill(Paint::ACCENT)));
        assert_eq!(u.take_damage(v), Some(Rect::new(10., 10., 50., 20.)));
        let mut pixels = vec![0; 4000];
        let mut text = Text::default();
        for theme in [Theme::DARK, Theme::LIGHT] {
            u.theme = theme;
            let scene = u.scene(v, &mut text);
            scene.paint(&mut pixels, scene.bounds()).unwrap();
            assert_eq!(pixels[15 * 100 + 55], theme.accent);
            assert_eq!(pixels[15 * 100 + 65], theme.background);
            assert_eq!(pixels[15 * 100 + 20], theme.background);
        }
        let tree = u.semantics(v, "");
        assert_eq!(tree.nodes[0].1.label(), Some("Row"));
    }

    #[test]
    fn panels_block_and_modals_capture() {
        let mut u = Ui::default();
        let all = Rect::new(0., 0., 100., 100.);
        let behind = u.button("Behind", Style::Normal);
        u.set_bounds(behind, all);
        u.input(Input::Focus(behind));
        let panel = u.panel(Rect::new(20., 20., 40., 40.), Paint(Ink::Surface, 255), 0.);
        let item = u.button("Item", Style::Flat);
        u.set_bounds(item, Rect::new(20., 20., 40., 20.));
        u.set_parent(item, Some(panel));
        u.input(Input::Move(30., 50.));
        assert_eq!(u.hovered(), None);
        u.input(Input::Move(30., 30.));
        assert_eq!(u.hovered(), Some(item));
        u.input(Input::Move(90., 90.));
        assert_eq!(u.hovered(), Some(behind));

        assert!(u.set_modal(Some(panel)) && !u.set_modal(Some(item)));
        assert_eq!(u.focused(), None);
        u.input(Input::Move(90., 90.));
        assert_eq!(u.hovered(), None);
        assert!(u.input(Input::Down).outside);
        assert_eq!(u.input(Input::Click(behind)).activated, None);
        u.input(Input::Tab { reverse: false });
        u.input(Input::Tab { reverse: false });
        assert_eq!(u.focused(), Some(item));
        u.remove(panel);
        assert_eq!(u.modal(), None);
        u.input(Input::Move(30., 30.));
        assert_eq!(u.input(Input::Secondary).secondary, Some(behind));
        assert_eq!(u.pressed(), None);
    }

    #[test]
    fn long_labels_stay_readable() {
        let mut u = Ui::default();
        let v = Viewport::new(80, 30, 1.).unwrap();
        let id = u.label("A fairly ordinary sentence", 14., Align::Start);
        u.set_bounds(id, Rect::new(0., 0., 80., 30.));
        let mut text = Text::default();
        let mut drawn = |u: &Ui| {
            let mut pixels = vec![0; 80 * 30];
            u.scene(v, &mut text)
                .paint(&mut pixels, v.bounds())
                .unwrap();
            pixels
        };
        let elided = drawn(&u);
        u.set_overflow(id, Overflow::Fit { minimum: 14. });
        assert!(drawn(&u) == elided, "no room to shrink");
        u.set_overflow(id, Overflow::Fit { minimum: 1. });
        assert!(u.take_damage(v).is_some());
        let tiny = drawn(&u);
        assert!(tiny != elided);
        // The former behavior shrank without a limit.
        u.set_font(id, 14., Align::Start, false);
        let limited = drawn(&u);
        assert!(limited != tiny && limited != elided);
        u.set_font(id, 14., Align::Start, true);
        assert!(drawn(&u) == elided);
        // Text that fits looks the same either way.
        u.set_text(id, "Short");
        let short = drawn(&u);
        u.set_overflow(id, Overflow::Fit { minimum: 9. });
        assert!(drawn(&u) == short);
    }

    #[test]
    fn labels_with_a_kind_have_a_name() {
        let mut u = Ui::default();
        for kind in [Kind::Heading, Kind::Image, Kind::Progress(0.1)] {
            let id = u.label("Title", 12., Align::Start);
            u.set_bounds(id, Rect::new(0., 0., 20., 20.));
            u.set_kind(id, kind);
            let tree = u.semantics(Viewport::new(20, 20, 1.).unwrap(), "");
            let node = &tree.nodes[tree.nodes.len() - 2].1;
            assert_eq!(node.label(), Some("Title"));
        }
    }

    #[test]
    fn assistive_technology_sets_text() {
        use accesskit::{Action, ActionData};
        let mut u = Ui::default();
        let id = u.text_input("a").unwrap();
        let value = |s: &str| Some(ActionData::Value(s.into()));
        assert_eq!(u.access_value(id.node(), value("b")), None, "not visible");
        u.set_bounds(id, Rect::new(0., 0., 20., 20.));
        let tree = u.semantics(Viewport::new(20, 20, 1.).unwrap(), "");
        assert!(tree.nodes[0].1.supports_action(Action::SetValue));
        assert_eq!(u.access_value(id.node(), value("b\n")), None);
        assert_eq!(u.access_value(id.node(), None), None);
        assert_eq!(u.access_value(id.node(), value("b")), Some(id));
        assert_eq!(u.text(id), Some("b"));
        u.set_enabled(id, false);
        assert_eq!(u.access_value(id.node(), value("c")), None);
    }

    #[test]
    fn kinds_reach_assistive_technology() {
        let mut u = Ui::default();
        let bounds = Rect::new(0., 0., 20., 20.);
        for (kind, role) in [
            (Kind::Heading, Role::Heading),
            (Kind::Tab { selected: true }, Role::Tab),
            (Kind::Row { selected: true }, Role::ListItem),
            (Kind::MenuItem, Role::MenuItem),
            (Kind::Toggle(true), Role::CheckBox),
            (Kind::Progress(0.5), Role::ProgressIndicator),
            (Kind::ScrollBar(0.5), Role::ScrollBar),
            (Kind::Image, Role::Image),
        ] {
            let id = u.button("x", Style::Flat);
            u.set_bounds(id, bounds);
            u.set_kind(id, kind);
            let tree = u.semantics(Viewport::new(20, 20, 1.).unwrap(), "");
            let node = &tree.nodes[tree.nodes.len() - 2].1;
            assert_eq!(node.role(), role);
            match kind {
                Kind::Tab { .. } | Kind::Row { .. } => assert_eq!(node.is_selected(), Some(true)),
                Kind::Toggle(_) => assert_eq!(node.toggled(), Some(accesskit::Toggled::True)),
                Kind::Progress(_) | Kind::ScrollBar(_) => {
                    assert_eq!(node.numeric_value(), Some(50.))
                }
                _ => {}
            }
        }
    }
}
