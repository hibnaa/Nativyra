//! Retained layout. Heights may depend on widths but never the other way
//! round, so five passes over the tree settle everything: preferred widths
//! upwards, widths downwards, preferred heights upwards, heights and
//! positions downwards, and finally rounding to physical pixels. Each pass
//! visits only what changed and uses its own stack instead of recursion.
use crate::{
    grid::{self, Grid},
    style::{Display, Justify, LARGEST, Layout, Length, Place},
};
use nativyra_core::Rect;

type Slot = u32;
const NONE: Slot = u32::MAX;

/// Identity of a node. It finds nothing after the node was removed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct LayoutId {
    slot: Slot,
    generation: u32,
}

struct Node {
    generation: u32,
    used: bool,
    /// Its own input changed.
    dirty: bool,
    /// Something below has work left. Then so does every ancestor.
    below: bool,
    /// Has a new place inside its parent.
    moved: bool,
    /// Children move because the offset changed.
    scrolled: bool,
    measured: bool,
    parent: Slot,
    first: Slot,
    last: Slot,
    previous: Slot,
    next: Slot,
    tag: u64,
    style: Layout,
    grid: Option<Box<Grid>>,

    /// Content size without a limit and the least width it accepts.
    natural: Option<(f64, f64, f64)>,
    /// Height of the content for the last limited width.
    fitted: Option<(f64, f64)>,

    // Outer sizes, smallest and preferred.
    min_w: f64,
    pref_w: f64,
    min_h: f64,
    pref_h: f64,
    /// Preferred height of the content with padding.
    content_h: f64,
    // Settled size and place relative to the parent, not yet mirrored.
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    offset: f64,
    /// Position in the window before rounding.
    at: (f64, f64),
    rect: Rect,
}
impl Node {
    fn new(generation: u32, style: Layout, tag: u64) -> Self {
        Self {
            generation,
            used: true,
            dirty: true,
            below: false,
            moved: true,
            scrolled: false,
            measured: false,
            parent: NONE,
            first: NONE,
            last: NONE,
            previous: NONE,
            next: NONE,
            tag,
            style,
            grid: None,
            natural: None,
            fitted: None,
            min_w: 0.,
            pref_w: 0.,
            min_h: 0.,
            pref_h: 0.,
            content_h: 0.,
            x: 0.,
            y: 0.,
            // Different from every result, so that the first one counts.
            w: f64::NAN,
            h: f64::NAN,
            offset: 0.,
            at: (0., 0.),
            rect: Rect::default(),
        }
    }
    fn busy(&self) -> bool {
        self.dirty || self.below
    }
    fn padding_x(&self) -> f64 {
        f64::from(self.style.padding.start) + f64::from(self.style.padding.end)
    }
    fn padding_y(&self) -> f64 {
        f64::from(self.style.padding.top) + f64::from(self.style.padding.bottom)
    }
    fn inner_w(&self) -> f64 {
        (self.w - self.padding_x()).max(0.)
    }
    /// Height that children are arranged in.
    fn inner_h(&self) -> f64 {
        let h = if self.style.scroll {
            self.h.max(self.content_h)
        } else {
            self.h
        };
        (h - self.padding_y()).max(0.)
    }
    fn limit_w(&self, w: f64) -> f64 {
        w.min(upper(self.style.max_width)).max(self.min_w)
    }
    fn limit_h(&self, h: f64) -> f64 {
        h.min(upper(self.style.max_height)).max(self.min_h)
    }
    /// Least width where the parent does not shrink its children.
    fn least_w(&self) -> f64 {
        match self.style.width {
            Length::Px(_) => self.pref_w,
            _ => self.min_w,
        }
    }
    fn least_h(&self) -> f64 {
        match self.style.height {
            Length::Px(_) => self.pref_h,
            _ => self.min_h,
        }
    }
    /// Width inside `space`, filling it when stretched.
    fn width_in(&self, space: f64, stretch: bool) -> f64 {
        let own = match (part(self.style.width, space), self.style.aspect) {
            (Some(w), _) => w,
            // The width follows from the height.
            (None, Some(_)) if matches!(self.style.height, Length::Px(_)) => self.pref_w,
            _ if stretch => space,
            _ => self.pref_w.min(space),
        };
        self.limit_w(own)
    }
    fn height_in(&self, space: f64, stretch: bool) -> f64 {
        let own = match (part(self.style.height, space), self.style.aspect) {
            (Some(h), _) => h,
            (None, Some(aspect)) => self.w / f64::from(aspect),
            _ if stretch => space,
            _ => self.pref_h,
        };
        self.limit_h(own)
    }
}
fn upper(limit: Option<f32>) -> f64 {
    limit.unwrap_or(LARGEST).into()
}
fn part(length: Length, space: f64) -> Option<f64> {
    match length {
        Length::Auto => None,
        Length::Px(v) => Some(v.into()),
        Length::Part(v) => Some((f64::from(v) * space).min(LARGEST.into())),
    }
}
/// Start of something inside a larger space. What is too large starts at the
/// beginning, where it can still be read.
fn aligned(place: Place, space: f64, size: f64) -> f64 {
    let free = (space - size).max(0.);
    match place {
        Place::Stretch | Place::Start => 0.,
        Place::Center => free * 0.5,
        Place::End => free,
    }
}
/// First position and additional distance between neighbors.
fn justified(justify: Justify, free: f64, count: usize) -> (f64, f64) {
    let (free, count) = (free.max(0.), count as f64);
    match justify {
        Justify::Start => (0., 0.),
        Justify::Center => (free * 0.5, 0.),
        Justify::End => (free, 0.),
        Justify::Between if count > 1. => (0., free / (count - 1.)),
        Justify::Between => (0., 0.),
        Justify::Around => (free / count * 0.5, free / count),
        Justify::Evenly => (free / (count + 1.), free / (count + 1.)),
    }
}

/// One child along a row or column.
struct Flexible {
    slot: Slot,
    size: f64,
    weight: f64,
    /// Largest change of its size.
    room: f64,
}
/// Divide the space that is left or missing by weight. Children at their
/// limit leave the division, the ones that get there first going first.
fn flex(items: &mut [Flexible], free: f64, order: &mut Vec<usize>) {
    order.clear();
    order.extend((0..items.len()).filter(|&i| items[i].weight > 0. && items[i].room > 0.));
    let ratio = |i: usize| items[i].room / items[i].weight;
    order.sort_unstable_by(|&a, &b| ratio(a).total_cmp(&ratio(b)).then(a.cmp(&b)));
    let sign = free.signum();
    let mut rest = free.abs();
    let mut weights = 0.;
    // Suffix sums avoid cancellation between very different weights.
    let sums: Vec<f64> = order
        .iter()
        .rev()
        .map(|&i| {
            weights += items[i].weight;
            weights
        })
        .collect();
    for (n, &i) in order.iter().enumerate() {
        let unit = rest / sums[sums.len() - 1 - n];
        let change = (unit * items[i].weight).min(items[i].room);
        items[i].size += sign * change;
        rest = (rest - change).max(0.);
    }
}

#[derive(Default)]
struct Scratch {
    items: Vec<Flexible>,
    order: Vec<usize>,
    lengths: Vec<f64>,
}

/// Arranges nodes with a [`Layout`]. Sizes are logical pixels and results are
/// absolute positions whose edges lie on physical pixels, so neighbors touch
/// without a gap at any scale. Knows nothing about controls: `tag` is for the
/// owner.
#[derive(Default)]
pub struct LayoutTree {
    nodes: Vec<Node>,
    free: Vec<Slot>,
    changed: Vec<(u64, Rect)>,
    scratch: Scratch,
    scale: f64,
    mirrored: bool,
}
impl LayoutTree {
    fn slot(&self, id: LayoutId) -> Option<Slot> {
        let node = self.nodes.get(id.slot as usize)?;
        (node.used && node.generation == id.generation).then_some(id.slot)
    }
    fn node(&self, slot: Slot) -> &Node {
        &self.nodes[slot as usize]
    }
    fn node_mut(&mut self, slot: Slot) -> &mut Node {
        &mut self.nodes[slot as usize]
    }
    pub fn len(&self) -> usize {
        self.nodes.len() - self.free.len()
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Add a node without a parent. None for a style that is not
    /// [`valid`](Layout::valid).
    pub fn insert(&mut self, style: Layout, tag: u64) -> Option<LayoutId> {
        if !style.valid() {
            return None;
        }
        let slot = match self.free.pop() {
            Some(slot) => {
                let generation = self.node(slot).generation.wrapping_add(1);
                *self.node_mut(slot) = Node::new(generation, style, tag);
                slot
            }
            None => {
                let slot = Slot::try_from(self.nodes.len())
                    .ok()
                    .filter(|&s| s < NONE)?;
                self.nodes.push(Node::new(0, style, tag));
                slot
            }
        };
        let generation = self.node(slot).generation;
        Some(LayoutId { slot, generation })
    }
    /// Remove a node. Its children stay without a parent.
    pub fn remove(&mut self, id: LayoutId) -> bool {
        let Some(slot) = self.slot(id) else {
            return false;
        };
        self.detach(slot);
        let mut child = self.node(slot).first;
        while child != NONE {
            let node = self.node_mut(child);
            (node.parent, node.previous) = (NONE, NONE);
            child = std::mem::replace(&mut node.next, NONE);
        }
        let node = self.node_mut(slot);
        node.used = false;
        node.grid = None;
        self.free.push(slot);
        true
    }
    pub fn style(&self, id: LayoutId) -> Option<&Layout> {
        self.slot(id).map(|s| &self.node(s).style)
    }
    /// False for an invalid style, which changes nothing, and for an unknown
    /// node.
    pub fn set_style(&mut self, id: LayoutId, style: Layout) -> bool {
        let Some(slot) = self.slot(id).filter(|_| style.valid()) else {
            return false;
        };
        if self.node(slot).style != style {
            self.node_mut(slot).style = style;
            self.touch(slot);
            // The parent reads most of it.
            let parent = self.node(slot).parent;
            if parent != NONE {
                self.touch(parent);
            }
        }
        true
    }
    /// Whether the size comes from the callback of
    /// [`compute`](Self::compute). Only used without children.
    pub fn set_measured(&mut self, id: LayoutId, measured: bool) {
        if let Some(slot) = self.slot(id)
            && self.node(slot).measured != measured
        {
            self.node_mut(slot).measured = measured;
            self.remeasure(id);
        }
    }
    /// The content of a measured node changed.
    pub fn remeasure(&mut self, id: LayoutId) {
        if let Some(slot) = self.slot(id) {
            let node = self.node_mut(slot);
            (node.natural, node.fitted) = (None, None);
            self.touch(slot);
        }
    }
    /// Replace all children. False when that would make a node its own
    /// ancestor, or for unknown or repeated nodes, which changes nothing.
    pub fn set_children(&mut self, id: LayoutId, children: &[LayoutId]) -> bool {
        let Some(slot) = self.slot(id) else {
            return false;
        };
        let mut child = self.node(slot).first;
        let same = children.iter().all(|c| {
            let same = child != NONE && self.slot(*c) == Some(child);
            if same {
                child = self.node(child).next;
            }
            same
        });
        if same && child == NONE {
            return true;
        }
        let mut sorted: Vec<Slot> = Vec::with_capacity(children.len());
        for child in children {
            let Some(child) = self.slot(*child) else {
                return false;
            };
            sorted.push(child);
        }
        sorted.sort_unstable();
        if sorted.windows(2).any(|w| w[0] == w[1]) || sorted.binary_search(&slot).is_ok() {
            return false;
        }
        // Only a node with children can be an ancestor.
        let nested = sorted.iter().any(|&c| self.node(c).first != NONE);
        let mut above = if nested { slot } else { NONE };
        while above != NONE {
            if sorted.binary_search(&above).is_ok() {
                return false;
            }
            above = self.node(above).parent;
        }
        while self.node(slot).first != NONE {
            self.detach(self.node(slot).first);
        }
        for child in children {
            self.detach(child.slot);
            let last = self.node(slot).last;
            let node = self.node_mut(child.slot);
            (node.parent, node.previous) = (slot, last);
            // The place inside the parent is new even if it looks the same.
            node.moved = true;
            if last == NONE {
                self.node_mut(slot).first = child.slot;
            } else {
                self.node_mut(last).next = child.slot;
            }
            self.node_mut(slot).last = child.slot;
        }
        self.node_mut(slot).below = true;
        self.touch(slot);
        true
    }
    pub fn parent(&self, id: LayoutId) -> Option<LayoutId> {
        let slot = self.node(self.slot(id)?).parent;
        (slot != NONE).then(|| LayoutId {
            slot,
            generation: self.node(slot).generation,
        })
    }
    /// Take a node with everything below it out of its parent.
    pub fn take_out(&mut self, id: LayoutId) {
        if let Some(slot) = self.slot(id) {
            self.detach(slot);
        }
    }
    fn detach(&mut self, slot: Slot) {
        let node = self.node_mut(slot);
        let (parent, left, right) = (node.parent, node.previous, node.next);
        (node.parent, node.previous, node.next) = (NONE, NONE, NONE);
        if parent == NONE {
            return;
        }
        if left == NONE {
            self.node_mut(parent).first = right;
        } else {
            self.node_mut(left).next = right;
        }
        if right == NONE {
            self.node_mut(parent).last = left;
        } else {
            self.node_mut(right).previous = left;
        }
        self.touch(parent);
    }
    fn touch(&mut self, slot: Slot) {
        self.node_mut(slot).dirty = true;
        self.climb(slot);
    }
    fn climb(&mut self, slot: Slot) {
        let mut parent = self.node(slot).parent;
        while parent != NONE && !self.node(parent).below {
            self.node_mut(parent).below = true;
            parent = self.node(parent).parent;
        }
    }

    /// Settled absolute rectangle.
    pub fn rect(&self, id: LayoutId) -> Option<Rect> {
        self.slot(id).map(|s| self.node(s).rect)
    }
    /// Height that everything inside a node needs, with padding.
    pub fn content_height(&self, id: LayoutId) -> Option<f32> {
        self.slot(id).map(|s| self.node(s).content_h as f32)
    }
    pub fn offset(&self, id: LayoutId) -> Option<f32> {
        self.slot(id).map(|s| self.node(s).offset as f32)
    }
    /// Move the children of a [`scroll`](Layout::scroll) node up. The offset
    /// is kept within the content by the next `compute`, which also applies
    /// it. False when nothing changes.
    pub fn set_offset(&mut self, id: LayoutId, offset: f64) -> bool {
        let Some(slot) = self.slot(id).filter(|_| offset.is_finite()) else {
            return false;
        };
        let node = self.node_mut(slot);
        let limit = (node.content_h - node.h).max(0.);
        // Before the first layout there is no limit yet.
        let limit = if limit.is_nan() { offset } else { limit };
        let offset = offset.min(limit).max(0.);
        if !node.style.scroll || node.offset == offset {
            return false;
        }
        (node.offset, node.scrolled) = (offset, true);
        self.climb(slot);
        true
    }

    /// Bring everything below a parentless node up to date and return the tag
    /// and rectangle of each node that got a new one. The node itself is placed
    /// in `area` like the child of a [`Stack`](Display::Stack).
    ///
    /// `measure` gets the tag of a measured node and either no limit or a
    /// width, and returns the size of its content. The result may be wider
    /// than the limit. A limit of zero asks for the least possible width. It
    /// must depend on nothing else but `scale`, or on what is reported with
    /// [`remeasure`](Self::remeasure). Sizes that are not finite count as
    /// zero.
    pub fn compute(
        &mut self,
        root: LayoutId,
        area: Rect,
        scale: f32,
        right_to_left: bool,
        mut measure: impl FnMut(u64, Option<f32>) -> (f32, f32),
    ) -> &[(u64, Rect)] {
        self.changed.clear();
        let finite = [area.x, area.y, area.w, area.h].map(|v| v.abs() <= LARGEST);
        let Some(top) = self
            .slot(root)
            .filter(|&s| self.node(s).parent == NONE)
            .filter(|_| finite == [true; 4] && (1e-3..=1e3).contains(&scale))
        else {
            return &self.changed;
        };
        if (self.scale, self.mirrored) != (scale.into(), right_to_left) {
            (self.scale, self.mirrored) = (scale.into(), right_to_left);
            // Roots are computed one by one, but the setting holds for all.
            for i in 0..self.nodes.len() {
                let node = &mut self.nodes[i];
                (node.natural, node.fitted) = (None, None);
                (node.dirty, node.moved) = (true, true);
                node.below = node.first != NONE;
            }
        }
        let mut open = Vec::new();
        let mut seen = Vec::new();

        // 1. Preferred widths from the leaves up.
        self.collect(top, &mut open, &mut seen, |_, _| {});
        for &slot in seen.iter().rev() {
            if self.node(slot).dirty {
                self.preferred_width(slot, &mut measure);
            }
        }
        // 2. Widths from the top down.
        let space = f64::from(area.w.max(0.));
        let node = self.node(top);
        let absolute = node.style.absolute;
        let w = match absolute {
            Some(i) => outside(node, i.start, i.end, space, Node::width_in),
            None => node.width_in(space, node.style.justify_self == Place::Stretch),
        };
        self.set_w(top, w);
        self.collect(top, &mut open, &mut seen, Self::widths);
        // 3. Preferred heights from the leaves up.
        for &slot in seen.iter().rev() {
            if self.node(slot).dirty {
                self.preferred_height(slot, &mut measure);
            }
        }
        // 4. Heights and places from the top down.
        let node = self.node(top);
        let align = node.style.align_self.unwrap_or_default();
        let space = (space, f64::from(area.h.max(0.)));
        let h = match absolute {
            Some(i) => outside(node, i.top, i.bottom, space.1, Node::height_in),
            None => node.height_in(space.1, align == Place::Stretch),
        };
        let (x, y) = match absolute {
            Some(i) => (
                edge(i.start, i.end, space.0, w),
                edge(i.top, i.bottom, space.1, h),
            ),
            None => (
                aligned(node.style.justify_self, space.0, w),
                aligned(align, space.1, h),
            ),
        };
        self.set_h(top, h);
        self.set_place(top, x, y);
        self.collect(top, &mut open, &mut seen, Self::heights);
        // 5. Rounded window positions.
        let x = if right_to_left { space.0 - x - w } else { x };
        self.settle(top, (f64::from(area.x) + x, f64::from(area.y) + y));
        for &slot in &seen {
            let node = self.node_mut(slot);
            (node.dirty, node.below) = (false, false);
        }
        &self.changed
    }
    /// List nodes with work left, parents first. `visit` runs on the dirty
    /// ones and may make children dirty.
    fn collect(
        &mut self,
        top: Slot,
        open: &mut Vec<Slot>,
        seen: &mut Vec<Slot>,
        mut visit: impl FnMut(&mut Self, Slot),
    ) {
        seen.clear();
        open.clear();
        open.push(top);
        while let Some(slot) = open.pop() {
            if !self.node(slot).busy() {
                continue;
            }
            seen.push(slot);
            if self.node(slot).dirty {
                visit(self, slot);
            }
            let mut child = self.node(slot).first;
            while child != NONE {
                let node = self.node(child);
                if node.busy() {
                    open.push(child);
                }
                child = node.next;
            }
        }
    }
    /// Children in the flow of their parent.
    fn flow(&self, slot: Slot) -> impl Iterator<Item = Slot> + Clone + '_ {
        self.all(slot)
            .filter(|&s| self.node(s).style.absolute.is_none())
    }
    fn all(&self, slot: Slot) -> impl Iterator<Item = Slot> + Clone + '_ {
        let first = self.node(slot).first;
        std::iter::successors((first != NONE).then_some(first), |&s| {
            let next = self.node(s).next;
            (next != NONE).then_some(next)
        })
    }

    fn preferred_width(
        &mut self,
        slot: Slot,
        measure: &mut impl FnMut(u64, Option<f32>) -> (f32, f32),
    ) {
        let node = self.node(slot);
        let gap = f64::from(node.style.gap.0);
        let (mut min, mut preferred) = (0f64, 0f64);
        if node.first == NONE {
            if node.measured {
                let natural = node.natural.unwrap_or_else(|| {
                    let (w, h) = sane(measure(node.tag, None));
                    (w, h, sane(measure(node.tag, Some(0.))).0.min(w))
                });
                self.node_mut(slot).natural = Some(natural);
                (min, preferred) = (natural.2, natural.0);
            }
        } else if node.style.display == Display::Grid {
            let mut grid = self.node_mut(slot).grid.take().unwrap_or_default();
            let children = self.flow(slot).map(|c| (c, &self.node(c).style));
            let node = self.node(slot);
            grid.place(&node.style, children);
            let items = grid.cells.iter().map(|c| {
                let child = self.node(c.slot);
                (c.column, c.columns, child.least_w(), child.pref_w)
            });
            grid::measure(&node.style.columns, &mut grid.columns, gap, items);
            let gaps = gap * grid.columns.len().saturating_sub(1) as f64;
            min = grid.columns.iter().map(|c| c.0).sum::<f64>() + gaps;
            preferred = grid.columns.iter().map(|c| c.1).sum::<f64>() + gaps;
            self.node_mut(slot).grid = Some(grid);
        } else {
            let row = node.style.display == Display::Row;
            let mut count = 0;
            for child in self.flow(slot) {
                let child = self.node(child);
                let mut width = child.pref_w;
                if row && let Length::Px(basis) = child.style.basis {
                    width = child.limit_w(basis.into());
                }
                let least = match (row, child.style.shrink) {
                    (true, 0.) => width,
                    (true, _) => child.min_w,
                    (false, _) => child.least_w(),
                };
                if row {
                    preferred += width;
                } else {
                    preferred = preferred.max(width);
                }
                if row && !node.style.wrap {
                    min += least;
                } else {
                    min = min.max(least);
                }
                count += 1;
            }
            if row && count > 1 {
                let gaps = gap * f64::from(count - 1);
                preferred += gaps;
                if !node.style.wrap {
                    min += gaps;
                }
            }
        }
        let node = self.node_mut(slot);
        let padding = node.padding_x();
        let content = min + padding;
        let own = match (node.style.width, node.style.height, node.style.aspect) {
            (Length::Px(w), ..) => w.into(),
            (_, Length::Px(h), Some(aspect)) => f64::from(h) * f64::from(aspect),
            _ => preferred + padding,
        };
        let own = own.min(upper(node.style.max_width));
        let least = match node.style.min_width {
            Some(least) => f64::from(least),
            None => content.min(own),
        };
        let new = (least, own.max(least));
        if (node.min_w, node.pref_w) != new {
            (node.min_w, node.pref_w) = new;
            self.dirty_parent(slot);
        }
    }
    fn dirty_parent(&mut self, slot: Slot) {
        let parent = self.node(slot).parent;
        if parent != NONE {
            self.node_mut(parent).dirty = true;
        }
    }
    fn set_w(&mut self, slot: Slot, w: f64) {
        let node = self.node_mut(slot);
        let w = w.clamp(0., LARGEST.into());
        if node.w != w {
            node.w = w;
            node.dirty = true;
        }
    }
    fn set_h(&mut self, slot: Slot, h: f64) {
        let node = self.node_mut(slot);
        let h = h.clamp(0., LARGEST.into());
        if node.h != h {
            node.h = h;
            node.dirty = true;
        }
    }
    fn set_place(&mut self, slot: Slot, x: f64, y: f64) {
        let node = self.node_mut(slot);
        if (node.x, node.y) != (x, y) {
            (node.x, node.y, node.moved) = (x, y, true);
        }
    }

    /// Give each child its width.
    fn widths(&mut self, slot: Slot) {
        if self.node(slot).first == NONE {
            return;
        }
        let node = self.node(slot);
        let (space, gap) = (node.inner_w(), f64::from(node.style.gap.0));
        let (outer, align, wrap) = (node.w, node.style.align, node.style.wrap);
        let (display, first) = (node.style.display, node.first);
        let mut scratch = std::mem::take(&mut self.scratch);
        match display {
            Display::Row => {
                scratch.items.clear();
                for child in self.flow(slot) {
                    let node = self.node(child);
                    let size = part(node.style.basis, space)
                        .map_or_else(|| node.width_in(space, false), |b| node.limit_w(b));
                    // Without a limit from the parent, a preferred width counts
                    // in full and shrinks by weight.
                    let size = if node.style.basis == Length::Auto
                        && node.style.width == Length::Auto
                        && !wrap
                    {
                        node.limit_w(node.pref_w)
                    } else {
                        size
                    };
                    scratch.items.push(Flexible {
                        slot: child,
                        size,
                        weight: 0.,
                        room: 0.,
                    });
                }
                let mut rest = &mut scratch.items[..];
                while !rest.is_empty() {
                    let end = if wrap {
                        line(rest, space, gap)
                    } else {
                        rest.len()
                    };
                    let (items, more) = rest.split_at_mut(end);
                    self.divide(items, space, gap, true, &mut scratch.order);
                    for item in items {
                        self.set_w(item.slot, item.size);
                    }
                    rest = more;
                }
            }
            Display::Grid => {
                let node = self.node_mut(slot);
                if let Some(grid) = node.grid.take() {
                    let columns = &self.node(slot).style.columns;
                    grid::resolve(columns, &grid.columns, space, gap, &mut scratch.lengths);
                    for cell in &grid.cells {
                        let lengths = &scratch.lengths[cell.column..cell.column + cell.columns];
                        let area = lengths.iter().sum::<f64>() + gap * (cell.columns - 1) as f64;
                        let child = self.node(cell.slot);
                        let stretch = child.style.justify_self == Place::Stretch;
                        self.set_w(cell.slot, child.width_in(area, stretch));
                    }
                    self.node_mut(slot).grid = Some(grid);
                }
            }
            _ => {
                let mut child = first;
                while child != NONE {
                    let node = self.node(child);
                    let next = node.next;
                    if node.style.absolute.is_none() {
                        let place = if display == Display::Stack {
                            node.style.justify_self
                        } else if wrap {
                            // Several columns share the width.
                            Place::Start
                        } else {
                            node.style.align_self.unwrap_or(align)
                        };
                        let w = node.width_in(space, place == Place::Stretch);
                        self.set_w(child, w);
                    }
                    child = next;
                }
            }
        }
        self.scratch = scratch;
        let mut child = self.node(slot).first;
        while child != NONE {
            let node = self.node(child);
            let next = node.next;
            if let Some(i) = node.style.absolute {
                let w = outside(node, i.start, i.end, outer, Node::width_in);
                self.set_w(child, w);
            }
            child = next;
        }
    }
    /// Grow or shrink the children of one line.
    fn divide(
        &self,
        items: &mut [Flexible],
        space: f64,
        gap: f64,
        horizontal: bool,
        order: &mut Vec<usize>,
    ) {
        let used = items.iter().map(|i| i.size).sum::<f64>() + gap * (items.len() - 1) as f64;
        let free = space - used;
        for item in &mut *items {
            let node = self.node(item.slot);
            let s = &node.style;
            let (min, max) = if horizontal {
                (node.min_w, upper(s.max_width))
            } else {
                (node.min_h, upper(s.max_height))
            };
            (item.weight, item.room) = if free > 0. {
                (s.grow.into(), max - item.size)
            } else {
                (f64::from(s.shrink) * item.size, item.size - min)
            };
        }
        flex(items, free, order);
    }

    fn preferred_height(
        &mut self,
        slot: Slot,
        measure: &mut impl FnMut(u64, Option<f32>) -> (f32, f32),
    ) {
        let node = self.node(slot);
        let gap = f64::from(node.style.gap.1);
        // Smallest height after shrinking everything that can shrink.
        let (mut min, mut content) = (0f64, 0f64);
        if node.first == NONE {
            if let Some(natural) = node.natural.filter(|_| node.measured) {
                let w = node.inner_w();
                content = if w >= natural.0 {
                    natural.1
                } else if let Some((_, h)) = node.fitted.filter(|f| f.0 == w) {
                    h
                } else {
                    let h = sane(measure(node.tag, Some(w as f32))).1;
                    self.node_mut(slot).fitted = Some((w, h));
                    h
                };
                min = content;
            }
        } else if node.style.display == Display::Grid {
            if let Some(mut grid) = self.node_mut(slot).grid.take() {
                let items = grid.cells.iter().map(|c| {
                    let child = self.node(c.slot);
                    (c.row, c.rows, child.least_h(), child.pref_h)
                });
                grid::measure(&self.node(slot).style.rows, &mut grid.rows, gap, items);
                let gaps = gap * grid.rows.len().saturating_sub(1) as f64;
                min = grid.rows.iter().map(|r| r.0).sum::<f64>() + gaps;
                content = grid.rows.iter().map(|r| r.1).sum::<f64>() + gaps;
                self.node_mut(slot).grid = Some(grid);
            }
        } else {
            match node.style.display {
                Display::Column => {
                    let mut count = 0;
                    for child in self.flow(slot) {
                        let child = self.node(child);
                        let height = match child.style.basis {
                            Length::Px(basis) => child.limit_h(basis.into()),
                            _ => child.pref_h,
                        };
                        let least = if child.style.shrink == 0. {
                            height
                        } else {
                            child.min_h
                        };
                        content += height;
                        if node.style.wrap {
                            min = min.max(least);
                        } else {
                            min += least;
                        }
                        count += 1;
                    }
                    let gaps = gap * f64::from((count - 1).max(0));
                    content += gaps;
                    if !node.style.wrap {
                        min += gaps;
                    }
                }
                Display::Row if node.style.wrap => {
                    let (space, across) = (node.inner_w(), f64::from(node.style.gap.0));
                    let (mut x, mut height, mut lines) = (0., 0f64, 0);
                    for child in self.flow(slot) {
                        let child = self.node(child);
                        if lines > 0 && x + across + child.w <= space + SLACK {
                            x += across + child.w;
                            height = height.max(child.pref_h);
                            continue;
                        }
                        content += height;
                        (x, height, lines) = (child.w, child.pref_h, lines + 1);
                    }
                    content += height + gap * f64::from((lines - 1).max(0));
                    min = content;
                }
                _ => {
                    for child in self.flow(slot) {
                        let child = self.node(child);
                        content = content.max(child.pref_h);
                        min = min.max(child.least_h());
                    }
                }
            }
        }
        let node = self.node_mut(slot);
        let content = content + node.padding_y();
        let min = min + node.padding_y();
        let own = match (node.style.height, node.style.aspect) {
            (Length::Px(h), _) => h.into(),
            (_, Some(aspect)) => node.w / f64::from(aspect),
            _ => content,
        };
        let own = own.min(upper(node.style.max_height));
        let least = match node.style.min_height {
            Some(least) => f64::from(least),
            None if node.style.scroll => node.padding_y().min(own),
            None => min.min(own),
        };
        node.content_h = content;
        let new = (least, own.max(least));
        if (node.min_h, node.pref_h) != new {
            (node.min_h, node.pref_h) = new;
            self.dirty_parent(slot);
        }
    }

    /// Give each child its height and place.
    fn heights(&mut self, slot: Slot) {
        if self.node(slot).first == NONE {
            return;
        }
        let node = self.node(slot);
        let style = &node.style;
        let (width, space) = (node.inner_w(), node.inner_h());
        let (gap_x, gap_y) = (f64::from(style.gap.0), f64::from(style.gap.1));
        let (left, top) = (f64::from(style.padding.start), f64::from(style.padding.top));
        let (align, justify, wrap) = (style.align, style.justify, style.wrap);
        let outer = (node.w, node.h);
        let (display, first) = (style.display, node.first);
        let mut scratch = std::mem::take(&mut self.scratch);
        scratch.items.clear();
        match display {
            Display::Row => {
                for child in self.flow(slot) {
                    scratch.items.push(Flexible {
                        slot: child,
                        size: self.node(child).w,
                        weight: 0.,
                        room: 0.,
                    });
                }
                let mut y = top;
                let mut rest = &mut scratch.items[..];
                let mut several = false;
                while !rest.is_empty() {
                    let end = if wrap {
                        line(rest, width, gap_x)
                    } else {
                        rest.len()
                    };
                    let (items, more) = rest.split_at_mut(end);
                    let tallest = items.iter().map(|i| self.node(i.slot).pref_h);
                    several |= !more.is_empty();
                    let height = if several {
                        tallest.fold(0., f64::max)
                    } else {
                        space
                    };
                    let used = items.iter().map(|i| i.size).sum::<f64>();
                    let free = width - used - gap_x * (items.len() - 1) as f64;
                    let (start, more_gap) = justified(justify, free, items.len());
                    let mut x = left + start;
                    for item in items {
                        let node = self.node(item.slot);
                        let place = node.style.align_self.unwrap_or(align);
                        let h = node.height_in(height, place == Place::Stretch);
                        self.set_h(item.slot, h);
                        self.set_place(item.slot, x, y + aligned(place, height, h));
                        x += item.size + gap_x + more_gap;
                    }
                    y += height + gap_y;
                    rest = more;
                }
            }
            Display::Column => {
                for child in self.flow(slot) {
                    let node = self.node(child);
                    let size = match part(node.style.basis, space) {
                        Some(basis) => node.limit_h(basis),
                        None => node.height_in(space, false),
                    };
                    scratch.items.push(Flexible {
                        slot: child,
                        size,
                        weight: 0.,
                        room: 0.,
                    });
                }
                let mut x = left;
                let mut rest = &mut scratch.items[..];
                while !rest.is_empty() {
                    let end = if wrap {
                        line(rest, space, gap_y)
                    } else {
                        rest.len()
                    };
                    let (items, more) = rest.split_at_mut(end);
                    self.divide(items, space, gap_y, false, &mut scratch.order);
                    let across = if wrap {
                        items.iter().map(|i| self.node(i.slot).w).fold(0., f64::max)
                    } else {
                        width
                    };
                    let used = items.iter().map(|i| i.size).sum::<f64>();
                    let free = space - used - gap_y * (items.len() - 1) as f64;
                    let (start, more_gap) = justified(justify, free, items.len());
                    let mut y = top + start;
                    for item in items {
                        let node = self.node(item.slot);
                        let place = node.style.align_self.unwrap_or(align);
                        let at = x + aligned(place, across, node.w);
                        self.set_h(item.slot, item.size);
                        self.set_place(item.slot, at, y);
                        y += item.size + gap_y + more_gap;
                    }
                    x += across + gap_x;
                    rest = more;
                }
            }
            Display::Grid => {
                if let Some(grid) = self.node_mut(slot).grid.take() {
                    let style = &self.node(slot).style;
                    let ends = |tracks: &[f64], from: f64, gap: f64| {
                        let mut at = from;
                        let mut spans = Vec::with_capacity(tracks.len());
                        for size in tracks {
                            spans.push((at, at + size));
                            at += size + gap;
                        }
                        spans
                    };
                    let lengths = &mut scratch.lengths;
                    grid::resolve(&style.columns, &grid.columns, width, gap_x, lengths);
                    let columns = ends(lengths, left, gap_x);
                    grid::resolve(&style.rows, &grid.rows, space, gap_y, lengths);
                    let rows = ends(lengths, top, gap_y);
                    for c in &grid.cells {
                        let (x, right) = (columns[c.column].0, columns[c.column + c.columns - 1].1);
                        let (y, bottom) = (rows[c.row].0, rows[c.row + c.rows - 1].1);
                        let node = self.node(c.slot);
                        let place = node.style.align_self.unwrap_or(align);
                        let h = node.height_in(bottom - y, place == Place::Stretch);
                        let x = x + aligned(node.style.justify_self, right - x, node.w);
                        self.set_h(c.slot, h);
                        self.set_place(c.slot, x, y + aligned(place, bottom - y, h));
                    }
                    self.node_mut(slot).grid = Some(grid);
                }
            }
            Display::Stack => {
                let mut child = first;
                while child != NONE {
                    let node = self.node(child);
                    let next = node.next;
                    if node.style.absolute.is_none() {
                        let place = node.style.align_self.unwrap_or(align);
                        let h = node.height_in(space, place == Place::Stretch);
                        let x = left + aligned(node.style.justify_self, width, node.w);
                        self.set_h(child, h);
                        self.set_place(child, x, top + aligned(place, space, h));
                    }
                    child = next;
                }
            }
        }
        self.scratch = scratch;
        let mut child = self.node(slot).first;
        while child != NONE {
            let node = self.node(child);
            let (next, w) = (node.next, node.w);
            if let Some(i) = node.style.absolute {
                let h = outside(node, i.top, i.bottom, outer.1, Node::height_in);
                self.set_h(child, h);
                let x = edge(i.start, i.end, outer.0, w);
                self.set_place(child, x, edge(i.top, i.bottom, outer.1, h));
            }
            child = next;
        }
    }

    /// Turn relative places into rounded absolute ones.
    fn settle(&mut self, top: Slot, at: (f64, f64)) {
        let mut open = vec![(top, at, false)];
        while let Some((slot, at, shifted)) = open.pop() {
            let scale = self.scale;
            // Exact halves are common. Moving the limit away from them keeps
            // both sides of a shared edge together despite tiny errors.
            let snap = |v: f64| ((v * scale + 0.5 + 1e-5).floor() / scale) as f32;
            let node = self.node_mut(slot);
            let old = node.offset;
            node.offset = if node.style.scroll {
                old.min((node.content_h - node.h).max(0.))
            } else {
                0.
            };
            let shifted = shifted || node.scrolled || node.at != at || node.offset != old;
            node.at = at;
            (node.moved, node.scrolled) = (false, false);
            let (x, y) = (snap(at.0), snap(at.1));
            let rect = Rect::new(x, y, snap(at.0 + node.w) - x, snap(at.1 + node.h) - y);
            if node.rect != rect {
                node.rect = rect;
                let tag = node.tag;
                self.changed.push((tag, rect));
            }
            let node = self.node(slot);
            // Whole pixels, or rows would change their size while scrolling.
            let offset = (node.offset * scale).round() / scale;
            let (dirty, width, mut child) = (node.dirty, node.w, node.first);
            while child != NONE {
                let node = self.node(child);
                if shifted || dirty || node.busy() || node.moved || node.scrolled {
                    let x = if self.mirrored {
                        width - node.x - node.w
                    } else {
                        node.x
                    };
                    open.push((child, (at.0 + x, at.1 + node.y - offset), shifted));
                }
                child = node.next;
            }
        }
    }
}
/// Rounding errors that do not start a new line.
const SLACK: f64 = 1e-6;
/// How many of the items fit on one line, at least one.
fn line(items: &[Flexible], space: f64, gap: f64) -> usize {
    let mut used = -gap;
    let fits = items.iter().take_while(|i| {
        used += gap + i.size;
        used <= space + SLACK
    });
    fits.count().max(1)
}
fn sane((w, h): (f32, f32)) -> (f64, f64) {
    let size = |v: f32| {
        if v.is_finite() {
            f64::from(v.clamp(0., LARGEST))
        } else {
            0.
        }
    };
    (size(w), size(h))
}
/// Size of an absolute child between two optional insets.
fn outside(
    node: &Node,
    start: Option<f32>,
    end: Option<f32>,
    space: f64,
    size: impl Fn(&Node, f64, bool) -> f64,
) -> f64 {
    let inset = |v: Option<f32>| f64::from(v.unwrap_or(0.));
    let free = (space - inset(start) - inset(end)).max(0.);
    size(node, free, start.is_some() && end.is_some())
}
fn edge(start: Option<f32>, end: Option<f32>, space: f64, size: f64) -> f64 {
    match (start, end) {
        (Some(start), _) => start.into(),
        (None, Some(end)) => space - f64::from(end) - size,
        (None, None) => 0.,
    }
}
