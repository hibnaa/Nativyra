//! Automatic layout. Controls with a [`Layout`] form a tree next to the
//! control tree, which [`Ui::layout`] turns into bounds. All others keep the
//! bounds they were given.
use super::*;
use nativyra_layout::{LayoutId, LayoutTree};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Direction {
    #[default]
    LeftToRight,
    /// Layouts, alignment and arrow keys are mirrored.
    RightToLeft,
}

/// A node belongs to the control in the slot while both agree about it.
type Member = (Slot, LayoutId);

#[derive(Default)]
pub(super) struct Arrange {
    tree: LayoutTree,
    /// Groups with new, moved or removed children.
    stale: Vec<Member>,
    /// Nodes without a parent, outer ones first.
    roots: Vec<Member>,
    /// May have become roots.
    loose: Vec<Member>,
    /// Shown again after their bounds were cleared.
    shown: Vec<Member>,
    /// Scroll areas.
    areas: Vec<Member>,
    pub direction: Direction,
    /// Wanted before it had a place on screen.
    focus: Option<Id>,
    reveal: Option<Id>,
    pub window: Option<Viewport>,
    /// Trees with new bounds.
    trees: Vec<Id>,
}
/// Vertical scrolling of a group.
pub(super) struct Scroller {
    bar: Scrollbar,
    /// Padding that the application asked for, without the bar.
    end: f32,
    /// Place, content and offset that the bar shows.
    shown: Option<(Rect, f32, f32)>,
    steady: Option<Steady>,
}
/// What keeps a [`Feed`] still while the heights of rows above change.
#[derive(Default)]
pub(super) struct Steady {
    /// Stay at the end when rows are added there.
    pub follow: bool,
    /// The end was in view at the last layout.
    pub at_end: bool,
    /// Offset at the last layout.
    pub offset: f64,
    /// Offset that the user wants, before shorter content limits it.
    wanted: f64,
    /// Rows in order, with the top and bottom that they had below the top of
    /// the area. None when that is not known yet.
    pub rows: Vec<(Id, Option<(f32, f32)>)>,
    /// Offset and heights of the area and its content that were reported.
    told: Option<(f64, f32, f32)>,
}
/// Width of a scroll bar, which is always kept free.
const BAR: f32 = 12.;
/// Space that [`Ui::reveal`] leaves around a control.
const MARGIN: f32 = 4.;

impl Steady {
    pub fn new() -> Self {
        Self {
            at_end: true,
            ..Default::default()
        }
    }
}

impl Arrange {
    pub fn forget(&mut self, node: &mut Entry) {
        if let Some(layout) = node.layout.take() {
            self.tree.remove(layout);
        }
    }
}

impl Ui {
    fn member(&self, slot: Slot) -> Option<Member> {
        Some((slot, self.controls.node(slot).layout?))
    }
    fn current(&self, (slot, layout): Member) -> bool {
        self.controls.node(slot).layout == Some(layout)
    }
    /// Arrange a control inside its parent, or leave that to the application
    /// again with None. Children of a group with a layout are arranged when
    /// they have one too. Where the parent has none, the control is placed in
    /// the parent's bounds or the window like in a [`Layout::stack`].
    ///
    /// Bounds change with the next call of [`layout`](Self::layout). Returns
    /// false for an unknown control or invalid numbers.
    ///
    /// ```
    /// # use nativyra_ui::*;
    /// # let mut ui = Ui::default();
    /// let page = ui.group(Rect::default());
    /// ui.set_layout(page, Some(Layout::column(8.)));
    /// let title = ui.label("Title", 20., Align::Start);
    /// ui.set_parent(title, Some(page));
    /// ui.set_layout(title, Some(Layout::default()));
    /// let window = Viewport::new(400, 300, 1.).unwrap();
    /// ui.layout(&mut Text::default(), window);
    /// assert_eq!(ui.bounds(title).unwrap().w, 400.);
    /// ```
    pub fn set_layout(&mut self, id: Id, layout: Option<Layout>) -> bool {
        let Some(slot) = self.slot(id) else {
            return false;
        };
        let group = self.controls.node(slot).group;
        let Some(mut layout) = layout else {
            let Some(old) = self.controls.node(slot).layout else {
                return true;
            };
            for child in self.controls.children(slot) {
                let child = self.member(child);
                self.arrange.loose.extend(child);
            }
            self.arrange.tree.remove(old);
            self.controls.node_mut(slot).layout = None;
            self.set_scroller(slot, None);
            return true;
        };
        if !layout.valid() {
            return false;
        }
        layout.scroll &= group;
        let end = layout.scroll.then_some(layout.padding.end);
        if layout.scroll {
            layout.padding.end += BAR;
        }
        if let Some(old) = self.controls.node(slot).layout {
            self.arrange.tree.set_style(old, layout);
        } else {
            let Some(new) = self.arrange.tree.insert(layout, slot.into()) else {
                return false;
            };
            self.arrange.tree.set_measured(new, !group);
            self.controls.node_mut(slot).layout = Some(new);
            self.arrange.stale.push((slot, new));
            self.adopted(slot);
        }
        self.set_scroller(slot, end);
        true
    }
    pub fn layout_of(&self, id: Id) -> Option<Layout> {
        let slot = self.slot(id)?;
        let mut layout = (self.arrange.tree)
            .style(self.controls.node(slot).layout?)?
            .clone();
        if let Some(scroller) = &self.controls.content(slot).scroller {
            layout.padding.end = scroller.end;
        }
        Some(layout)
    }
    /// Change part of a layout, starting from the default if there is none.
    /// Returns false like [`set_layout`](Self::set_layout).
    pub fn adjust(&mut self, id: Id, change: impl FnOnce(&mut Layout)) -> bool {
        let mut layout = self.layout_of(id).unwrap_or_default();
        change(&mut layout);
        self.set_layout(id, Some(layout))
    }
    /// Take a control with a layout out of view without a gap, or bring it
    /// back. Returns false for controls without a layout.
    pub fn set_hidden(&mut self, id: Id, hidden: bool) -> bool {
        let Some(slot) = self.slot(id) else {
            return false;
        };
        let Some(member) = self.member(slot) else {
            return false;
        };
        let node = self.controls.node_mut(slot);
        if std::mem::replace(&mut node.hidden, hidden) == hidden {
            return true;
        }
        self.adopted(slot);
        if hidden {
            self.set_bounds(id, Rect::default());
        } else {
            self.arrange.shown.push(member);
        }
        true
    }
    pub fn hidden(&self, id: Id) -> bool {
        self.slot(id).is_some_and(|s| self.controls.node(s).hidden)
    }
    /// The parent of a control changed, or whether it takes part.
    pub(super) fn adopted(&mut self, slot: Slot) {
        let Some(member) = self.member(slot) else {
            return;
        };
        self.arrange.tree.take_out(member.1);
        let node = self.controls.node(slot);
        if !node.hidden {
            let parent = node.parent;
            let parent = self.member(parent);
            self.arrange.stale.extend(parent);
            self.arrange.loose.push(member);
        }
    }
    /// The natural size of a control changed.
    pub(super) fn resized(&mut self, id: Id) {
        if let Some(slot) = self.slot(id)
            && let Some(layout) = self.controls.node(slot).layout
        {
            self.arrange.tree.remeasure(layout);
        }
    }
    /// Measure everything again, for example after another font was chosen.
    pub fn remeasure(&mut self) {
        self.reshape_text();
        let mut at = self.controls.node(ROOT).after;
        while at != ROOT {
            let node = self.controls.node(at);
            at = node.after;
            if let Some(layout) = node.layout {
                self.arrange.tree.remeasure(layout);
            }
        }
    }
    /// Reading direction of the interface. Texts find their own direction.
    pub fn set_direction(&mut self, direction: Direction) {
        if std::mem::replace(&mut self.arrange.direction, direction) != direction {
            self.painted = None;
            self.semantics.restart();
        }
    }
    pub fn direction(&self) -> Direction {
        self.arrange.direction
    }
    pub(super) fn mirrored(&self) -> bool {
        self.arrange.direction == Direction::RightToLeft
    }

    /// For hosts: arrange what changed. Call it before
    /// [`scene`](Self::scene), damage and accessibility are read, for every
    /// frame. Costs next to nothing when nothing changed. Returns whether
    /// anything moved.
    pub fn layout(&mut self, text: &mut Text, v: Viewport) -> bool {
        if self.arrange.window.replace(v) != Some(v) {
            // Their places were chosen for the old window.
            self.close_popups();
        }
        self.answer_measures(text, v);
        for (area, _) in self.arrange.areas.clone() {
            let id = self.id(area);
            let offset = self.scroll_offset(id).unwrap_or(0.);
            if let Some(Some(steady)) = self.steady_mut(id) {
                steady.wanted = offset;
            }
        }
        let mut moved = self.arrange_once(text, v);
        if self.hold_places() {
            moved |= self.arrange_once(text, v);
        }
        if self.place_tip() {
            moved |= self.arrange_once(text, v);
        }
        if let Some(id) = self.arrange.focus.take() {
            self.input(Input::Focus(id));
        }
        if let Some(id) = self.arrange.reveal.take()
            && self.reveal(id)
        {
            self.arrange.reveal = None;
            moved |= self.arrange_once(text, v);
        }
        self.enter_dialog();
        self.note_places();
        self.settle_text(text, v);
        if !moved {
            return false;
        }
        // Input continues with what is now at the same place.
        if let Some((x, y)) = self.pointer {
            let hover = self.hit(x, y);
            if hover != self.hover {
                for id in [self.hover, hover].into_iter().flatten() {
                    self.mark(id);
                }
                self.hover = hover;
            }
        }
        if self.pressed.is_some_and(|id| !self.interactive(id)) {
            self.pressed = None;
        }
        self.keep_focus();
        true
    }
    fn arrange_once(&mut self, text: &mut Text, v: Viewport) -> bool {
        self.update_members();
        let mut tree = std::mem::take(&mut self.arrange.tree);
        let roots = std::mem::take(&mut self.arrange.roots);
        let mut moved = false;
        for &(slot, layout) in &roots {
            let node = self.controls.node(slot);
            let area = if node.parent == ROOT {
                v.bounds()
            } else {
                self.controls.node(node.parent).rect
            };
            if node.hidden || !area.valid() {
                continue;
            }
            let measure = |tag: u64, limit| self.measure(tag as Slot, limit, text, v.scale());
            let changed = tree.compute(layout, area, v.scale(), self.mirrored(), measure);
            moved |= !changed.is_empty();
            for &(tag, rect) in changed {
                self.move_to(tag as Slot, rect);
            }
        }
        for member in std::mem::take(&mut self.arrange.shown) {
            if self.current(member)
                && !self.controls.node(member.0).hidden
                && let Some(rect) = tree.rect(member.1)
            {
                self.move_to(member.0, rect);
                moved = true;
            }
        }
        (self.arrange.tree, self.arrange.roots) = (tree, roots);
        self.place_bars();
        for id in std::mem::take(&mut self.arrange.trees) {
            self.refresh_tree(id);
        }
        moved
    }
    /// Bring the shape of the layout tree up to date.
    fn update_members(&mut self) {
        let mut stale = std::mem::take(&mut self.arrange.stale);
        stale.sort_unstable_by_key(|m| m.0);
        stale.dedup();
        for (slot, layout) in stale {
            if !self.current((slot, layout)) || !self.controls.node(slot).group {
                continue;
            }
            let children = self.controls.children(slot).into_iter();
            let nodes = children.map(|c| self.controls.node(c));
            let nodes: Vec<_> = nodes
                .filter(|n| !n.hidden)
                .filter_map(|n| n.layout)
                .collect();
            self.arrange.tree.set_children(layout, &nodes);
        }
        let mut loose = std::mem::take(&mut self.arrange.loose);
        if loose.is_empty() {
            let stays = |m: &Member| self.current(*m);
            if self.arrange.roots.iter().all(stays) {
                return;
            }
        }
        loose.append(&mut self.arrange.roots);
        loose.retain(|&(slot, layout)| {
            self.current((slot, layout))
                && self.arrange.tree.parent(layout).is_none()
                && !self.controls.node(slot).hidden
        });
        loose.sort_unstable_by_key(|m| m.0);
        loose.dedup();
        // The area of one root may come from another further out.
        loose.sort_by_cached_key(|m| {
            let depth = self.controls.path(m.0).count();
            (depth, self.controls.node(m.0).key)
        });
        self.arrange.roots = loose;
    }
    pub(super) fn steady_mut(&mut self, area: Id) -> Option<&mut Option<Steady>> {
        let scroller = self.control_mut(area)?.scroller.as_deref_mut()?;
        Some(&mut scroller.steady)
    }
    fn steady(&self, area: Member) -> Option<&Steady> {
        let scroller = self.controls.content(area.0).scroller.as_deref();
        scroller?.steady.as_ref().filter(|_| self.current(area))
    }
    /// Scroll so that rows stay where they were on screen, apart from what the
    /// user scrolled. Returns whether that needs another layout.
    fn hold_places(&mut self) -> bool {
        let mut moved = false;
        for member in self.arrange.areas.clone() {
            let Some(steady) = self.steady(member) else {
                continue;
            };
            let node = self.controls.node(member.0);
            let (id, area) = (node.id, node.rect);
            let offset = self.scroll_offset(id).unwrap_or(0.);
            let by = steady.wanted - steady.offset;
            if steady.follow && steady.at_end && by > -0.5 {
                moved |= self.scroll_to(id, f64::from(f32::MAX));
                continue;
            }
            let known = steady.rows.iter().filter_map(|&(row, place)| {
                let slot = self.slot(row)?;
                Some((self.controls.node(slot).rect, place?))
            });
            // The first one that is still in view, or the last one above it.
            let mut best = None;
            for (rect, (top, bottom)) in known {
                best = Some((rect, top));
                if f64::from(bottom) > by {
                    break;
                }
            }
            let Some((rect, top)) = best.filter(|b| b.0.valid()) else {
                continue;
            };
            let off = f64::from(rect.y - area.y) - (f64::from(top) - by);
            if off.abs() > 0.5 {
                moved |= self.scroll_to(id, offset + off);
            }
        }
        moved
    }
    /// Remember where rows are, and report when another part is in view.
    fn note_places(&mut self) {
        for member in self.arrange.areas.clone() {
            let Some(steady) = self.steady(member) else {
                continue;
            };
            let rows: Vec<Id> = steady.rows.iter().map(|r| r.0).collect();
            let node = self.controls.node(member.0);
            let (id, area) = (node.id, node.rect);
            let place = |row: Id| {
                let r = self.bounds(row).filter(|r| r.valid())?;
                Some((r.y - area.y, r.y + r.h - area.y))
            };
            let rows = rows.into_iter().map(|row| (row, place(row))).collect();
            let offset = self.scroll_offset(id).unwrap_or(0.);
            let at_end = offset >= self.scroll_limit(member.0) - 1.;
            let content = self.arrange.tree.content_height(member.1).unwrap_or(0.);
            let told = Some((offset, area.h, content));
            let Some(Some(steady)) = self.steady_mut(id) else {
                continue;
            };
            (steady.rows, steady.offset) = (rows, offset);
            steady.at_end = at_end;
            if std::mem::replace(&mut steady.told, told) != told {
                self.events.push(Event::Scrolled(id));
            }
        }
    }
    /// The shape of a group changed without adding or removing a control.
    pub(super) fn reordered(&mut self, slot: Slot) {
        let member = self.member(slot);
        self.arrange.stale.extend(member);
        self.touch(slot, Stale::Own);
    }
    /// New bounds from the layout. Unlike [`Ui::set_bounds`] this keeps
    /// pointer capture, so that a control can be dragged by layout.
    fn move_to(&mut self, slot: Slot, rect: Rect) {
        let old = std::mem::replace(&mut self.controls.node_mut(slot).rect, rect);
        if old == rect {
            return;
        }
        // Most of a scrolled page is out of view and needs no repainting.
        let area = self.controls.path(slot).skip(1).take(64);
        let area = area.map(|p| self.controls.node(p)).find(|p| p.scroll);
        let area = area.map(|p| p.rect);
        for r in [old, rect].map(|r| self.extent(slot, r)) {
            match area {
                None => self.damage(r),
                Some(area) => {
                    if let Some(r) = r.intersect(area) {
                        self.damage(r);
                    }
                }
            }
        }
        self.touch(slot, Stale::Tree);
        let c = self.controls.content(slot);
        if matches!(c.widget.as_deref(), Some(widget::Widget::Tree(_))) {
            self.arrange.trees.push(self.id(slot));
        }
    }

    /// Natural size of a control, or the one it takes within a width.
    fn measure(&self, slot: Slot, limit: Option<f32>, text: &mut Text, scale: f32) -> (f32, f32) {
        let c = self.controls.content(slot);
        let line = (self.font(c) * scale * 1.4).ceil() / scale;
        // Whole physical pixels, or rounding could cut off the last letter.
        let mut width = |s: &str| {
            let (w, _) = text.measure(s, self.font(c) * scale).unwrap_or_default();
            if w > 0. { (w.ceil() + 1.) / scale } else { 0. }
        };
        if let Some(size) = c
            .widget
            .as_deref()
            .and_then(|w| self.natural_size(w, c, limit, line, &mut width))
        {
            return size;
        }
        if let Some(area) = c.editor.as_ref().and_then(|e| e.area.as_ref()) {
            return self.measure_area(slot, area, limit, text, scale);
        }
        if c.editor.is_some() {
            return (limit.map_or(FIELD, |l| l.clamp(NARROW, FIELD)), line + 12.);
        }
        if c.button.is_some() {
            let icon = c.icon.as_ref().map_or(0., |i| i.1);
            if icon > 0. && c.text.is_empty() {
                return (icon + 12., icon + 12.);
            }
            let w = width(&c.text) + Self::icon_room(c) + 24.;
            return (w, line.max(icon) + 12.);
        }
        if c.text.is_empty() {
            return (0., 0.);
        }
        match (limit, c.overflow) {
            (None, _) => (width(&c.text), line),
            // Shrinking starts later than cutting off.
            (Some(l), Overflow::Fit { minimum }) => {
                let least = width(&c.text) * (minimum / c.size).min(1.);
                (l.max(least), line)
            }
            (Some(l), Overflow::Elide) => (l, line),
        }
    }

    /// Turn a group into a scroll area or back.
    fn set_scroller(&mut self, slot: Slot, end: Option<f32>) {
        let id = self.id(slot);
        let Some(end) = end else {
            if let Some(scroller) = self.controls.content_mut(slot).scroller.take() {
                self.controls.node_mut(slot).scroll = false;
                self.remove(scroller.bar.id());
                self.touch(slot, Stale::Tree);
            }
            return;
        };
        if let Some(scroller) = &mut self.controls.content_mut(slot).scroller {
            scroller.end = end;
            return;
        }
        let bar = Scrollbar::new(self);
        if let Some(c) = self.control_mut(bar.id()) {
            c.bar_of = Some(id);
        }
        self.set_parent(bar.id(), Some(id));
        self.controls.content_mut(slot).scroller = Some(Box::new(Scroller {
            bar,
            end,
            shown: None,
            steady: None,
        }));
        self.controls.node_mut(slot).scroll = true;
        self.touch(slot, Stale::Tree);
        let member = self.member(slot);
        self.arrange.areas.extend(member);
    }
    fn place_bars(&mut self) {
        let mut areas = std::mem::take(&mut self.arrange.areas);
        areas.retain(|&m| self.current(m) && self.controls.node(m.0).scroll);
        for &(slot, layout) in &areas {
            let Some(mut scroller) = self.controls.content_mut(slot).scroller.take() else {
                continue;
            };
            let r = self.controls.node(slot).rect;
            let x = if self.mirrored() {
                r.x
            } else {
                r.x + (r.w - BAR).max(0.)
            };
            let place = Rect::new(x, r.y, BAR.min(r.w), r.h);
            let content = self.arrange.tree.content_height(layout).unwrap_or(0.);
            let offset = self.arrange.tree.offset(layout).unwrap_or(0.);
            let shown = Some((place, content, offset));
            // Half a pixel is not worth a bar.
            let content = if content > r.h + 0.5 { content } else { 0. };
            let changed = std::mem::replace(&mut scroller.shown, shown) != shown;
            if changed {
                let bar = &mut scroller.bar;
                bar.layout(self, place, content.into(), offset.into());
            }
            self.controls.content_mut(slot).scroller = Some(scroller);
            if changed {
                self.touch(slot, Stale::Own);
            }
        }
        self.arrange.areas = areas;
    }
    pub(super) fn describe_scroll(&self, slot: Slot, node: &mut accesskit::Node) {
        let Some(layout) = self.controls.node(slot).layout else {
            return;
        };
        let tree = &self.arrange.tree;
        let offset = f64::from(tree.offset(layout).unwrap_or(0.));
        let limit = self.scroll_limit(slot);
        node.set_scroll_y(offset.min(limit));
        node.set_scroll_y_min(0.);
        node.set_scroll_y_max(limit);
    }
    fn scroll_limit(&self, slot: Slot) -> f64 {
        let node = self.controls.node(slot);
        let content = node
            .layout
            .and_then(|l| self.arrange.tree.content_height(l));
        f64::from((content.unwrap_or(0.) - node.rect.h).max(0.))
    }
    /// Position of a scroll area, a group whose [`Layout::scroll`] is set.
    pub fn scroll_offset(&self, id: Id) -> Option<f64> {
        let node = self.controls.node(self.slot(id).filter(|&s| s != ROOT)?);
        let offset = self
            .arrange
            .tree
            .offset(node.layout.filter(|_| node.scroll)?);
        offset.map(f64::from)
    }
    /// Scroll to a position from the top. Returns whether it is a new one,
    /// which the next layout shows.
    pub fn scroll_to(&mut self, id: Id, offset: f64) -> bool {
        let Some(slot) = self.slot(id) else {
            return false;
        };
        let layout = self.controls.node(slot).layout;
        let moved = layout.is_some_and(|l| self.arrange.tree.set_offset(l, offset));
        if moved {
            // Also when nothing inside moves by a whole pixel.
            self.touch(slot, Stale::Own);
            if matches!(self.steady_mut(id), Some(Some(_))) {
                self.events.push(Event::Scrolled(id));
            }
        }
        moved
    }
    /// For hosts: turn the wheel at the pointer position by logical pixels,
    /// positive towards later content. Returns false when nothing there could
    /// move, so that the application may use it.
    pub fn wheel(&mut self, pixels: f64) -> bool {
        let Some((x, y)) = self.pointer else {
            return false;
        };
        if let Some(moved) = self.popup_wheel(pixels) {
            return moved;
        }
        let mut top: Option<(Key, Slot)> = None;
        let start = self.modal.is_none();
        self.controls.walk(ROOT, start, |slot, node, reachable| {
            if !node.rect.contains(x, y) {
                return None;
            }
            let reachable = reachable || self.modal.holds(node.id);
            if reachable && top.is_none_or(|(key, _)| key < node.key) {
                top = Some((node.key, slot));
            }
            Some(reachable)
        });
        let Some((_, top)) = top else { return false };
        let path = self.controls.path(top);
        let areas: Vec<Id> = path.map(|s| self.id(s)).collect();
        areas.into_iter().any(|id| {
            if let Some(offset) = self.tree_offset(id) {
                return self.scroll_tree(id, offset + pixels);
            }
            if let Some(offset) = self.area_offset(id) {
                return self.scroll_area_to(id, offset + pixels);
            }
            let offset = self.scroll_offset(id).unwrap_or(0.);
            self.scroll_to(id, offset + pixels)
        })
    }
    /// Scroll all areas around a control as little as needed to show it.
    /// Returns whether anything will move.
    pub fn reveal(&mut self, id: Id) -> bool {
        let Some(slot) = self.slot(id) else {
            return false;
        };
        let node = self.controls.node(slot);
        if !node.rect.valid() {
            // Its place is known only after the next layout.
            let known = self
                .controls
                .path(slot)
                .any(|s| self.controls.node(s).layout.is_some());
            self.arrange.reveal = known.then_some(id);
            return false;
        }
        let (mut top, height) = (node.rect.y - MARGIN, node.rect.h + 2. * MARGIN);
        let areas: Vec<Slot> = self.controls.path(slot).skip(1).collect();
        let mut moved = false;
        for area in areas {
            let node = self.controls.node(area);
            if !node.scroll {
                continue;
            }
            let (r, id) = (node.rect, node.id);
            // The start of something too large matters more than its end.
            let down = (top + height - (r.y + r.h)).max(0.).min(top - r.y);
            let by = if top < r.y { top - r.y } else { down };
            let old = self.scroll_offset(id).unwrap_or(0.);
            if by != 0. && self.scroll_to(id, old + f64::from(by)) {
                moved = true;
                top -= (self.scroll_offset(id).unwrap_or(0.) - old) as f32;
            }
        }
        moved
    }
    /// Move the focus, if needed after the next layout has given the control
    /// a place.
    pub fn focus(&mut self, id: Id) {
        if !self.input(Input::Focus(id)).changed && self.focus != Some(id) {
            self.arrange.focus = Some(id);
        }
    }

    pub(super) fn drag_bar(&mut self, bar: Id) -> bool {
        let Some(area) = self.slot(bar).and_then(|s| self.controls.content(s).bar_of) else {
            return false;
        };
        let (Some(slot), Some((_, y))) = (self.slot(area), self.pointer) else {
            return false;
        };
        if self.tree_offset(area).is_some() {
            return self.drag_tree(area, y);
        }
        let Some(mut scroller) = self.controls.content_mut(slot).scroller.take() else {
            return false;
        };
        let offset = scroller.bar.drag(self, y);
        self.controls.content_mut(slot).scroller = Some(scroller);
        offset.is_some_and(|offset| self.scroll_to(area, offset))
    }
    pub(super) fn release_bar(&mut self, bar: Id) {
        let area = self.slot(bar).and_then(|s| self.controls.content(s).bar_of);
        if let Some(area) = area {
            self.release_tree(area);
        }
        if let Some(c) = area.and_then(|id| self.control_mut(id))
            && let Some(scroller) = &mut c.scroller
        {
            scroller.bar.release();
        }
    }
}
/// Natural and least width of a text field.
pub(super) const FIELD: f32 = 180.;
pub(super) const NARROW: f32 = 40.;
