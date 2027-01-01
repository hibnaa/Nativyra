//! Retained controls for the desktop driver or an embedding host.
mod area;
mod arrange;
mod build;
mod damage;
mod draw;
mod edit;
mod event;
mod feed;
#[cfg(feature = "inspect")]
mod inspect;
mod list;
mod look;
mod menu;
mod outline;
mod overlay;
mod paint;
pub use edit::Edit;
mod route;
mod scroll;
mod semantics;
mod state;
mod strings;
mod style;
mod table;
mod tree;
mod widget;
pub use area::Span;
pub use arrange::Direction;
pub use build::{Added, Builder};
pub use event::{Check, Event};
pub use feed::Feed;
#[cfg(feature = "inspect")]
pub use inspect::Inspection;
pub use list::VirtualList;
pub use look::{Fit, Gradient, Look, Picture, Shadow};
pub use menu::{Menu, MenuItem};
pub use nativyra_core::{Rect, Viewport};
pub use nativyra_layout::{
    Axis, Display, Edges, GridTrack, Insets, Justify, Layout, Length, Place,
};
use nativyra_render::rgb;
pub use nativyra_render::{Image, Scene, Text};
pub use outline::TreeItem;
pub use paint::{Cursor, Ink, Kind, Overflow, Paint, Piece};
pub use route::{Activation, Phase, Propagation};
pub use scroll::Scrollbar;
pub use semantics::Access;
pub use state::TextSignal;
pub use strings::Strings;
pub use style::Tokens;
pub use table::{
    Cell, Column, Row, RowContent, RowKeys, SelectionMode, Step, Table, TableChange, TableEvent,
};
use tree::{IdMap, Key, Node as Entry, ROOT, Slot, Stale, Tree};
pub use widget::{Modifiers, Press};

use std::{
    collections::HashMap,
    sync::atomic::{AtomicU64, Ordering},
};

/// Process-wide generation, independent of storage and traversal order. The
/// upper 16 bits stay zero. Accessibility nodes inside a control use them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Id(u64);
impl Id {
    fn fresh() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        Self(
            NEXT.try_update(Ordering::Relaxed, Ordering::Relaxed, |n| {
                (n < 1 << 48).then_some(n + 1)
            })
            .expect("exhausted control identities"),
        )
    }
    pub fn raw(self) -> u64 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    Normal,
    Secondary,
    Accent,
    /// No background until hovered, focused or selected.
    Flat,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Theme {
    pub background: u32,
    pub foreground: u32,
    pub surface: u32,
    pub secondary: u32,
    pub accent: u32,
    pub on_accent: u32,
    pub focus: u32,
    pub radius: f32,
}
impl Theme {
    pub const DARK: Self = Self {
        background: 0x101522,
        foreground: 0xf3f5ff,
        surface: 0x222b3e,
        secondary: 0x34425e,
        accent: 0x80e9c2,
        on_accent: 0x082b24,
        focus: 0xffce80,
        radius: 16.,
    };
    pub const LIGHT: Self = Self {
        background: 0xf0f3f8,
        foreground: 0x172238,
        surface: 0xffffff,
        secondary: 0xd6e2f6,
        accent: 0x09664f,
        on_accent: 0xffffff,
        focus: 0x8c3700,
        radius: 16.,
    };
    pub const CONTRAST: Self = Self {
        background: 0,
        foreground: 0xffffff,
        surface: 0x212121,
        secondary: 0x383838,
        accent: 0xffff00,
        on_accent: 0,
        focus: 0x00ffff,
        radius: 4.,
    };
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Align {
    #[default]
    Start,
    Center,
    End,
}
/// Content of a control. Geometry and links are in [`tree::Node`].
#[derive(Default)]
struct Control {
    editor: Option<Box<edit::Editor>>,
    signal: Option<TextSignal>,
    text: String,
    name: Option<String>,
    size: f32,
    align: Align,
    button: Option<Style>,
    live: bool,
    pieces: Vec<Piece>,
    kind: Option<Kind>,
    overflow: Overflow,
    panel: Option<(Paint, f32)>,
    placeholder: Option<String>,
    set_size: Option<usize>,
    set_position: Option<usize>,
    /// Columns of a table row.
    cells: Option<Box<semantics::Cells>>,
    widget: Option<Box<widget::Widget>>,
    tooltip: Option<String>,
    look: Option<Box<Look>>,
    /// With its size.
    icon: Option<(Picture, f32)>,
    scroller: Option<Box<arrange::Scroller>>,
    /// Scroll area that this control is the bar of.
    bar_of: Option<Id>,
}
pub enum Input {
    Move(f32, f32),
    Leave,
    Down,
    /// Press of the secondary button. Focuses without activating.
    Secondary,
    Up,
    Cancel,
    Tab {
        reverse: bool,
    },
    Activate,
    Focus(Id),
    Click(Id),
}
#[derive(Default, Debug, PartialEq)]
pub struct Response {
    pub changed: bool,
    pub activated: Option<Id>,
    /// Target of a secondary button press.
    pub secondary: Option<Id>,
    /// A button was pressed outside the open modal group.
    pub outside: bool,
}

pub struct Ui {
    tokens: IdMap<Tokens>,
    signals: HashMap<TextSignal, state::State>,
    controls: Tree,
    damage: damage::Damage,
    #[cfg(feature = "inspect")]
    trace: inspect::Trace,
    painted: Option<(Viewport, Theme)>,
    hover: Option<Id>,
    pressed: Option<Id>,
    focus: Option<Id>,
    /// Focus was last moved by keyboard, so show where it is.
    keyboard: bool,
    modal: overlay::Modal,
    pointer: Option<(f32, f32)>,
    modifiers: Modifiers,
    clicks: u32,
    /// Texts to measure with the next layout.
    measures: Vec<(Id, Vec<(String, f32)>)>,
    copied: Option<String>,
    semantics: semantics::Pending,
    arrange: arrange::Arrange,
    /// Field whose caret is in the dark phase of blinking.
    caret_hidden: Option<Id>,
    overlays: overlay::Overlays,
    events: event::Events,
    splitters: Vec<Id>,
    /// Text fields.
    fields: Vec<Id>,
    strings: Strings,
    text_scale: f32,
    pub theme: Theme,
}
impl Default for Ui {
    fn default() -> Self {
        Self {
            signals: HashMap::new(),
            tokens: IdMap::default(),
            controls: Tree::default(),
            damage: damage::Damage::default(),
            #[cfg(feature = "inspect")]
            trace: inspect::Trace::default(),
            painted: None,
            hover: None,
            pressed: None,
            focus: None,
            keyboard: false,
            modal: overlay::Modal::default(),
            caret_hidden: None,
            overlays: overlay::Overlays::default(),
            events: event::Events::default(),
            splitters: Vec::new(),
            fields: Vec::new(),
            strings: Strings::default(),
            text_scale: 1.,
            pointer: None,
            modifiers: Modifiers::default(),
            clicks: 1,
            measures: Vec::new(),
            copied: None,
            semantics: semantics::Pending::default(),
            arrange: arrange::Arrange::default(),
            theme: Theme::DARK,
        }
    }
}
/// State a control receives from its ancestors.
#[derive(Clone, Copy)]
struct Inherited {
    /// Intersection of all bounds so far, None before the first.
    clip: Option<Rect>,
    enabled: bool,
    /// Inside the modal group, or there is none.
    reachable: bool,
    /// Like `clip`, but scroll areas count as if they showed everything.
    reach: Option<Rect>,
    /// This control is visible or can be scrolled into view.
    present: bool,
    /// Inside a scroll area.
    scrolls: bool,
}
impl Inherited {
    /// Add one control. The clip is None when nothing of it is visible.
    fn enter(self, node: &Entry, modal: &overlay::Modal) -> (Option<Rect>, Self) {
        let clip = match self.clip {
            Some(outer) => node.rect.intersect(outer),
            None => node.rect.valid().then_some(node.rect),
        };
        let reach = match self.reach {
            Some(outer) => node.rect.intersect(outer),
            None => node.rect.valid().then_some(node.rect),
        };
        let inner = Self {
            reach: match reach {
                Some(_) if node.scroll => None,
                reach => Some(reach.unwrap_or_default()),
            },
            present: reach.is_some(),
            scrolls: self.scrolls || self.clip.is_some() && self.reach.is_none(),
            // An empty rectangle keeps everything below it hidden.
            clip: Some(clip.unwrap_or_default()),
            enabled: self.enabled && node.enabled,
            reachable: self.reachable || modal.holds(node.id),
        };
        (clip, inner)
    }
}
/// One visible control, ready to paint.
#[derive(Clone, Copy)]
struct Painted {
    key: Key,
    slot: Slot,
    /// Index of its resolved theme.
    theme: u32,
    enabled: bool,
    /// Physical pixels. Empty when only the shadow is visible.
    clip: Rect,
    /// Where the shadow may be.
    around: Rect,
}
impl Painted {
    fn dim(&self, mut color: [u8; 4]) -> [u8; 4] {
        if !self.enabled {
            color[3] = (u32::from(color[3]) * 100 / 255) as u8;
        }
        color
    }
}

impl Ui {
    fn insert(&mut self, text: String, size: f32, align: Align) -> Slot {
        self.touch(ROOT, Stale::Own);
        let slot = self.controls.insert(Control {
            text,
            size,
            align,
            ..Default::default()
        });
        self.touch(slot, Stale::Own);
        slot
    }
    fn id(&self, slot: Slot) -> Id {
        self.controls.node(slot).id
    }
    fn slot(&self, id: Id) -> Option<Slot> {
        self.controls.slot(id)
    }
    /// Content of a control that must exist.
    fn control(&self, id: Id) -> &Control {
        &self.controls[&id]
    }
    fn control_mut(&mut self, id: Id) -> Option<&mut Control> {
        let slot = self.slot(id)?;
        Some(self.controls.content_mut(slot))
    }
    pub fn label(&mut self, text: impl Into<String>, size: f32, align: Align) -> Id {
        let slot = self.insert(text.into(), size, align);
        self.id(slot)
    }
    pub fn button(&mut self, text: impl Into<String>, style: Style) -> Id {
        let slot = self.insert(text.into(), 21., Align::Center);
        self.controls.content_mut(slot).button = Some(style);
        self.controls.node_mut(slot).target = true;
        self.id(slot)
    }
    pub fn set_name(&mut self, id: Id, name: impl Into<String>) {
        let Some(slot) = self.slot(id) else { return };
        let name = Some(name.into());
        let c = self.controls.content_mut(slot);
        if c.name != name {
            c.name = name;
            self.touch(slot, Stale::Own);
        }
    }
    pub fn set_live(&mut self, id: Id, live: bool) {
        let Some(slot) = self.slot(id) else { return };
        let c = self.controls.content_mut(slot);
        if std::mem::replace(&mut c.live, live) != live {
            self.touch(slot, Stale::Own);
        }
    }
    pub fn resolve(&self, raw: u64) -> Option<Id> {
        self.slot(Id(raw)).map(|_| Id(raw))
    }
    pub fn focused(&self) -> Option<Id> {
        self.focus
    }
    pub fn group(&mut self, bounds: Rect) -> Id {
        let slot = self.insert(String::new(), 1., Align::Start);
        let node = self.controls.node_mut(slot);
        node.group = true;
        node.rect = bounds;
        node.id
    }
    /// Walk from the control to its ancestors without recursive tree traversal.
    pub fn path(&self, id: Id) -> impl Iterator<Item = Id> + '_ {
        let slot = self.slot(id).unwrap_or(ROOT);
        self.controls.path(slot).map(|s| self.id(s))
    }
    /// Direct children in paint order.
    pub fn children(&self, id: Id) -> impl Iterator<Item = Id> + '_ {
        let slots = self.slot(id).map(|s| self.controls.children(s));
        slots.into_iter().flatten().map(|s| self.id(s))
    }
    /// Parent bounds clip descendants. Coordinates remain window-relative.
    pub fn set_parent(&mut self, id: Id, parent: Option<Id>) -> bool {
        let Some(slot) = self.slot(id) else {
            return false;
        };
        let target = match parent.map(|p| self.slot(p)) {
            None => ROOT,
            Some(Some(p)) if self.controls.node(p).group => p,
            _ => return false,
        };
        // Only a control with children can be its new parent's ancestor.
        if target == slot
            || !self.controls.node(slot).leaf() && self.controls.path(target).any(|a| a == slot)
        {
            return false;
        }
        let old = self.controls.node(slot).parent;
        if old != target {
            self.controls.set_parent(slot, target);
            // Content of a pop-up lies above the page like the pop-up.
            let above = self.controls.node(target).key.above();
            if target != ROOT || self.controls.node(slot).key.above() {
                self.controls.raise(slot, above);
            }
            self.adopted(slot);
            self.recount(old);
            self.recount(target);
            self.touch(old, Stale::Own);
            self.touch(target, Stale::Own);
            self.touch(slot, Stale::Tree);
            self.mark(id);
            self.cancel_subtree(slot);
        }
        true
    }
    /// Damage and accessibility for a change that shows in both.
    /// Move a control with everything inside behind all others in the order of
    /// painting, focus and layout, which is that of creation otherwise.
    /// Pop-ups stay above. Returns false for an unknown Id.
    pub fn bring_to_front(&mut self, id: Id) -> bool {
        let Some(slot) = self.slot(id) else {
            return false;
        };
        if !self.controls.is_last(slot) {
            let node = self.controls.node(slot);
            let (above, parent) = (node.key.above(), node.parent);
            self.controls.move_to_end(slot, above);
            self.adopted(slot);
            self.recount(parent);
            self.touch(parent, Stale::Own);
            // The order of its rows or children in the tree stays the same.
            self.mark(id);
        }
        true
    }
    fn changed(&mut self, id: Id) {
        if self.caret_hidden == Some(id) {
            self.caret_hidden = None;
        }
        self.mark(id);
        if let Some(slot) = self.slot(id) {
            self.touch(slot, Stale::Own);
        }
        if (self.area(id)).is_some_and(|a| a.stale && a.lines.is_some()) {
            self.resized(id);
        }
    }
    fn below(&self, id: Option<Id>, ancestor: Slot) -> bool {
        id.and_then(|id| self.slot(id))
            .is_some_and(|slot| self.controls.path(slot).any(|a| a == ancestor))
    }
    fn cancel_subtree(&mut self, slot: Slot) {
        if self.below(self.hover, slot) {
            self.hover = None;
        }
        if self.below(self.pressed, slot) {
            self.pressed = None;
        }
        self.keep_focus();
    }
    /// Move the focus on when its control can no longer have it.
    fn keep_focus(&mut self) {
        if let Some(old) = self.focus
            && !self.interactive(old)
        {
            self.edit(Edit::Cancel, false);
            self.focus = self.next_focus(false);
            if let Some(new) = self.focus {
                self.mark(new)
            }
        }
    }
    pub fn remove(&mut self, id: Id) -> bool {
        let Some(slot) = self.slot(id) else {
            return false;
        };
        if self.is_dialog(id) {
            return self.close_dialog(id);
        }
        self.set_enabled(id, false);
        self.mark(id);
        if !self.signals.is_empty() {
            let mut bound = Vec::new();
            let mut visit = |slot| {
                if self.controls.content(slot).signal.is_some() {
                    bound.push(self.id(slot));
                }
            };
            visit(slot);
            self.controls.walk(slot, (), |s, _, ()| {
                visit(s);
                Some(())
            });
            for id in bound {
                self.unbind_text(id);
            }
        }
        let parent = self.controls.node(slot).parent;
        self.touch(parent, Stale::Own);
        let Self {
            controls,
            tokens,
            modal,
            semantics,
            arrange,
            ..
        } = self;
        controls.remove(slot, |node| {
            let id = node.id;
            arrange.forget(node);
            tokens.remove(&id);
            if modal.remove(id) {
                semantics.restart();
            }
        });
        self.recount(parent);
        self.drop_orphans();
        true
    }
    pub fn text(&self, id: Id) -> Option<&str> {
        self.slot(id)
            .map(|s| self.controls.content(s).text.as_str())
    }
    /// Replace the text of a control and of everything on the same signal. A
    /// text field takes one line without control characters up to its limit,
    /// see [`set_max_len`](Self::set_max_len). Other values are rejected
    /// whole, unlike pasted ones. Returns false when nothing changed.
    pub fn set_text(&mut self, id: Id, text: &str) -> bool {
        let Some(c) = self.control_mut(id) else {
            return false;
        };
        if c.editor.as_ref().is_some_and(|e| !e.accepts(text)) {
            return false;
        }
        if let Some(signal) = c.signal {
            return self.publish([(signal, text)]).unwrap_or(false);
        }
        if c.text == text {
            return false;
        }
        text.clone_into(&mut c.text);
        if let Some(editor) = &mut c.editor {
            editor.reset(text.len())
        }
        self.changed(id);
        self.resized(id);
        true
    }
    pub fn set_style(&mut self, id: Id, style: Style) {
        if let Some(c) = self.control_mut(id)
            && c.button.is_some()
            && c.button != Some(style)
        {
            c.button = Some(style);
            self.mark(id);
        }
    }
    /// Where the text is in its control. Rows of a list have it in the center
    /// at first.
    pub fn set_align(&mut self, id: Id, align: Align) {
        if let Some(control) = self.control_mut(id)
            && std::mem::replace(&mut control.align, align) != align
        {
            self.mark(id);
        }
    }
    pub fn set_bounds(&mut self, id: Id, rect: Rect) {
        let Some(slot) = self.slot(id) else { return };
        let old = std::mem::replace(&mut self.controls.node_mut(slot).rect, rect);
        if old != rect {
            self.damage(self.extent(slot, old));
            self.damage(self.extent(slot, rect));
            self.touch(slot, Stale::Tree);
            self.cancel_subtree(slot);
            self.refresh_tree(id);
        }
    }
    pub fn set_enabled(&mut self, id: Id, enabled: bool) {
        let Some(slot) = self.slot(id) else { return };
        let node = self.controls.node_mut(slot);
        if std::mem::replace(&mut node.enabled, enabled) != enabled {
            self.touch(slot, Stale::Tree);
            self.mark(id);
            self.recount(self.controls.node(slot).parent);
            if !enabled {
                self.cancel_subtree(slot)
            }
        }
    }
    fn clip(&self, slot: Slot) -> Option<Rect> {
        let r = self.controls.node(slot).rect;
        if !r.valid() {
            return None;
        }
        self.controls
            .path(slot)
            .skip(1)
            .try_fold(r, |r, p| r.intersect(self.controls.node(p).rect))
    }
    fn interactive(&self, id: Id) -> bool {
        self.slot(id).is_some_and(|slot| self.takes_input(slot))
    }
    fn takes_input(&self, slot: Slot) -> bool {
        self.controls.node(slot).target
            && self
                .controls
                .path(slot)
                .all(|p| self.controls.node(p).enabled)
            && self.present(slot)
            && self.reachable(slot)
    }
    /// Whether a control is visible or can be scrolled into view.
    fn present(&self, slot: Slot) -> bool {
        let r = self.controls.node(slot).rect;
        r.valid()
            && self
                .controls
                .path(slot)
                .skip(1)
                .try_fold(r, |r, p| match self.controls.node(p) {
                    p if p.scroll => p.rect.valid().then_some(p.rect),
                    p => r.intersect(p.rect),
                })
                .is_some()
    }
    fn next_focus(&self, reverse: bool) -> Option<Id> {
        // The order is a ring through ROOT, which is also the start when
        // nothing has focus.
        let mut at = self.focus.and_then(|id| self.slot(id)).unwrap_or(ROOT);
        for _ in 0..=self.controls.len() {
            let node = self.controls.node(at);
            at = if reverse { node.before } else { node.after };
            let node = self.controls.node(at);
            if at != ROOT && node.tab_stop && self.takes_input(at) {
                return Some(node.id);
            }
        }
        None
    }
    /// Topmost control at a position. Groups that miss it are skipped with
    /// all their content. A panel ends the search without being a target.
    fn hit(&self, x: f32, y: f32) -> Option<Id> {
        let mut top: Option<(Key, Option<Id>)> = None;
        let start = (true, self.modal.is_none());
        self.controls
            .walk(ROOT, start, |_, node, (enabled, reachable)| {
                if !node.rect.contains(x, y) {
                    return None;
                }
                let enabled = enabled && node.enabled;
                let reachable = reachable || self.modal.holds(node.id);
                let target = node.target && enabled && reachable;
                if node.pass {
                    return None;
                }
                if (target || node.panel) && top.is_none_or(|(key, _)| key < node.key) {
                    top = Some((node.key, target.then_some(node.id)));
                }
                Some((enabled, reachable))
            });
        top?.1
    }
    /// Move the focus and show where it is.
    fn focus_from_keyboard(&mut self, id: Id) {
        self.input(Input::Focus(id));
        if !std::mem::replace(&mut self.keyboard, true)
            && let Some(id) = self.focus
        {
            self.mark(id);
        }
    }
    pub fn hovered(&self) -> Option<Id> {
        self.hover
    }
    /// Keys held down, for example during a click.
    pub fn modifiers(&self) -> Modifiers {
        self.modifiers
    }
    /// For hosts: call when a modifier key changes.
    pub fn set_modifiers(&mut self, modifiers: Modifiers) {
        self.modifiers = modifiers;
    }
    /// How often the pointer was pressed in quick succession on the same
    /// control, 2 for a double click.
    pub fn clicks(&self) -> u32 {
        self.clicks
    }
    /// For hosts: call before [`Input::Down`]. Without it every click is
    /// a single one.
    pub fn set_clicks(&mut self, clicks: u32) {
        self.clicks = clicks.max(1);
    }
    /// Whether Space means anything to the control with the focus. Hosts pass
    /// it to the application otherwise.
    pub fn activates(&self) -> bool {
        self.focus
            .is_some_and(|id| self.control(id).button.is_some())
    }
    /// Ask for the width of the widest of some texts with their sizes in
    /// logical pixels. The answer is an [`Event::Measured`] for `id` after the
    /// next layout, because only that knows the fonts.
    pub fn measure_texts(&mut self, id: Id, texts: Vec<(String, f32)>) {
        self.measures.retain(|m| m.0 != id);
        self.measures.push((id, texts));
    }
    fn answer_measures(&mut self, text: &mut Text, v: Viewport) {
        let scale = v.scale();
        for (id, texts) in std::mem::take(&mut self.measures) {
            let mut width = |(line, size): &(String, f32)| {
                let whole = [(0, line.len() as u32)];
                let spans = text.spans(line, size * scale, &whole);
                spans.iter().map(|s| s.1).sum::<f32>() / scale
            };
            let width = texts.iter().map(&mut width).fold(0., f32::max);
            self.events.push(Event::Measured { id, width });
        }
    }
    pub fn input(&mut self, input: Input) -> Response {
        let moved = matches!(input, Input::Move(..) | Input::Down);
        let chosen = matches!(input, Input::Tab { .. } | Input::Focus(_) | Input::Click(_));
        let before = (self.focus, self.hover, self.pressed);
        let cancelled = matches!(input, Input::Cancel) && self.edit(Edit::Cancel, false);
        let mut activated = None;
        let mut secondary = None;
        let mut outside = false;
        let shown = self.keyboard;
        match input {
            Input::Move(x, y) => {
                self.pointer = Some((x, y));
                self.hover = self.hit(x, y);
            }
            Input::Leave => {
                self.hover = None;
                self.pointer = None
            }
            Input::Down | Input::Secondary => {
                outside = !self.modal.is_none()
                    && self.modal.groups().iter().all(|&m| {
                        let r = self.slot(m).and_then(|s| self.clip(s)).unwrap_or_default();
                        self.pointer.is_none_or(|(x, y)| !r.contains(x, y))
                    });
                self.keyboard = false;
                if !outside {
                    // List rows and scroll bars disappear while scrolling,
                    // which would move the focus to an unrelated control.
                    // A tree has the focus instead of its rows.
                    self.focus = self.hover.and_then(|id| {
                        let takes = |&id: &Id| {
                            let node = self.slot(id).map(|s| self.controls.node(s));
                            node.is_some_and(|n| {
                                n.target && (n.tab_stop || self.control(id).editor.is_some())
                            })
                        };
                        self.path(id).find(takes)
                    });
                }
                if matches!(input, Input::Down) {
                    self.pressed = self.hover;
                    if let Some(id) = self.pressed {
                        self.arm_link(id);
                    }
                } else {
                    secondary = self.hover;
                }
            }
            Input::Up => {
                if self.pressed == self.hover {
                    activated = self.pressed
                }
                if let Some(id) = self.pressed {
                    self.release_link(id, activated.is_some());
                }
                self.pressed = None;
            }
            Input::Cancel => {
                self.hover = None;
                self.pressed = None
            }
            Input::Tab { reverse } => {
                self.close_popups();
                self.keyboard = true;
                let here = self.focus;
                if !here.is_some_and(|id| self.step_link(id, reverse, false)) {
                    self.focus = self.next_focus(reverse);
                    if let Some(id) = self.focus.filter(|_| self.focus != here) {
                        self.step_link(id, reverse, true);
                    }
                }
            }
            Input::Activate => {
                self.clicks = 1;
                activated = self.focus
            }
            Input::Focus(id) => {
                if self.interactive(id) {
                    self.focus = Some(id)
                }
            }
            Input::Click(id) => {
                self.clicks = 1;
                if self.interactive(id) {
                    self.focus = Some(id);
                    activated = Some(id)
                }
            }
        }
        if self.focus != before.0
            && let Some(id) = before.0
            && let Some(editor) = self.control_mut(id).and_then(|c| c.editor.as_mut())
        {
            editor.cancel();
            self.events.push(Event::Left(id));
        }
        for (old, new) in [
            (before.0, self.focus),
            (before.1, self.hover),
            (before.2, self.pressed),
        ] {
            if old != new {
                for id in [old, new].into_iter().flatten() {
                    self.mark(id);
                }
            }
        }
        if self.focus != before.0 {
            self.caret_hidden = None;
        }
        if shown != self.keyboard
            && let Some(id) = self.focus
        {
            self.mark(id);
        }
        let mut scrolled = false;
        if moved && let Some(id) = self.pressed {
            scrolled = self.drag(id, before.2 != Some(id));
        } else if self.pressed.is_none()
            && let Some(id) = before.2
        {
            self.release_bar(id);
            self.release_text(id);
        }
        if chosen && let Some(id) = self.focus {
            scrolled |= self.reveal(id);
        }
        if self.focus != before.0
            && let Some(id) = before.0
        {
            scrolled |= self.commit_number(id);
        }
        if matches!(input, Input::Down | Input::Secondary | Input::Activate) {
            scrolled |= self.hide_tip();
        }
        if outside && self.close_popups() {
            // The press only closed them.
            outside = false;
            scrolled = true;
        }
        let mut activated =
            activated.filter(|&id| self.interactive(id) && self.control(id).button.is_some());
        if let Some(id) = activated {
            let keyboard = matches!(input, Input::Activate);
            let pointer = matches!(input, Input::Up);
            if self.choose(id, keyboard) || self.operate(id, pointer) {
                activated = None;
                scrolled = true;
            } else {
                self.events.push(Event::Activated(id));
            }
        }
        if self.hover != before.1 {
            self.enter_item();
        }
        scrolled |= self.aim();
        Response {
            secondary,
            outside,
            changed: cancelled
                || scrolled
                || shown != self.keyboard
                || before != (self.focus, self.hover, self.pressed),
            activated,
        }
    }
    /// Everything on screen in paint order, and the themes in use. Groups that
    /// are off screen are skipped with all their content.
    fn painted(&self, scale: f32, screen: Rect) -> (Vec<Painted>, Vec<Theme>) {
        let mut themes = vec![self.theme];
        let mut painted: Vec<Painted> = Vec::new();
        let mut sorted = true;
        let start = (self.outermost(), 0);
        self.controls
            .walk(ROOT, start, |slot, node, (outer, theme)| {
                let (clip, inner) = outer.enter(node, &self.modal);
                let clip = clip.map(|c| c.scale(scale));
                let clip = clip.filter(|c| c.intersect(screen).is_some());
                let mut around = screen;
                if self.controls.content(slot).look.is_some() {
                    around = outer.clip.map_or(screen, |c| c.scale(scale));
                    let extent = self.extent(slot, node.rect).scale(scale);
                    let seen = extent.intersect(around).and_then(|r| r.intersect(screen));
                    if clip.is_none() && (!node.rect.valid() || seen.is_none()) {
                        return None;
                    }
                }
                let visible = clip.is_some();
                if !visible && self.controls.content(slot).look.is_none() {
                    return None;
                }
                let clip = clip.unwrap_or_default();
                let mut theme: u32 = theme;
                if !self.tokens.is_empty()
                    && let Some(tokens) = self.tokens.get(&node.id)
                {
                    let resolved = tokens.over(&themes[theme as usize]);
                    theme = themes.len() as u32;
                    themes.push(resolved);
                }
                if !node.group || node.panel || node.target {
                    sorted &= painted.last().is_none_or(|last| last.key < node.key);
                    painted.push(Painted {
                        key: node.key,
                        slot,
                        theme,
                        enabled: inner.enabled,
                        clip,
                        around,
                    });
                }
                visible.then_some((inner, theme))
            });
        if !sorted {
            painted.sort_unstable_by_key(|p| p.key);
        }
        (painted, themes)
    }
    pub fn scene(&self, v: Viewport, text: &mut Text) -> Scene {
        text.begin_frame();
        let t = self.theme;
        let (width, height) = v.size();
        let mut scene = Scene::new(width, height, t.background);
        let s = v.scale();
        let (painted, themes) = self.painted(s, scene.bounds());
        // Outline of a tree, which goes above its rows.
        let shapes = |p: &Painted| 2 + self.controls.content(p.slot).pieces.len();
        scene.reserve(painted.iter().map(shapes).sum());
        let mut outline: Option<(Slot, Rect, Rect, [u8; 4])> = None;
        let ring = |scene: &mut Scene, r: Rect, clip: Rect, color| {
            scene.border(r, 4. * s, 2. * s, color, clip);
        };
        for item in painted {
            if let Some((tree, r, clip, color)) = outline
                && !self.controls.path(item.slot).any(|s| s == tree)
            {
                outline = None;
                ring(&mut scene, r, clip, color);
            }
            let c = self.controls.content(item.slot);
            let node = self.controls.node(item.slot);
            let t = &themes[item.theme as usize];
            let (id, clip) = (Some(node.id), item.clip);
            let r = node.rect.scale(s);
            self.draw_shadow(&item, t, &mut scene, s);
            if !clip.valid() {
                continue;
            }
            if node.group && node.target && self.focus == id && self.keyboard {
                outline = Some((item.slot, r, clip, rgb(t.focus)));
            }
            if self.draw_widget(&item, t, text, &mut scene, s) {
                continue;
            }
            let radius = self.corner(c, t) * s;
            if let Some((paint, _)) = c.panel {
                if !self.draw_gradient(&item, t, &mut scene, r, radius) {
                    scene.fill_clipped(r, radius, paint.resolve(t), clip);
                }
                self.draw_border(&item, t, &mut scene, s);
                self.draw_pieces(&item, t, text, &mut scene, s);
                continue;
            }
            if c.editor.is_some() {
                self.draw_editor(&item, t, text, &mut scene, s);
                continue;
            }
            let mut fg = t.foreground;
            if let Some(style) = c.button {
                let raised = style == Style::Normal && self.is_on_surface(item.slot, t);
                let bg = match style {
                    // It would not stand out from a dialog or card.
                    Style::Normal if raised => t.secondary,
                    Style::Normal => t.surface,
                    Style::Secondary => t.secondary,
                    Style::Accent => {
                        fg = t.on_accent;
                        t.accent
                    }
                    Style::Flat => t.accent,
                };
                let gap = style::contrast(t.focus, bg) < 3.;
                let mut bg = rgb(bg);
                if style == Style::Flat {
                    bg[3] = match c.kind {
                        Some(
                            Kind::Tab { selected: true }
                            | Kind::Row { selected: true }
                            | Kind::Submenu(true),
                        ) => 60,
                        _ => 0,
                    };
                }
                let mut rad = radius;
                let mut face = r;
                if self.focus == id && self.keyboard {
                    let mut ring = rgb(t.focus);
                    if style == Style::Flat {
                        // Nothing opaque covers the inside of the ring.
                        ring[3] = 110;
                    }
                    if let Some(kind) = c.kind
                        && kind.in_popup()
                    {
                        // The item that Enter would choose. It follows the
                        // pointer or arrows and is no focus of the page.
                        ring = rgb(t.accent);
                        ring[3] = 90;
                    }
                    scene.fill_clipped(r, rad, ring, clip);
                    face = r.inset(2. * s);
                    rad -= 2. * s;
                    if gap && style != Style::Flat {
                        // Keep similar colors apart.
                        scene.fill_clipped(face, rad, rgb(t.background), clip);
                        face = face.inset(2. * s);
                        rad -= 2. * s;
                    }
                }
                if !self.draw_gradient(&item, t, &mut scene, face, rad) && bg[3] > 0 {
                    scene.fill_clipped(face, rad, bg, clip);
                }
                if raised {
                    let mut edge = rgb(t.foreground);
                    edge[3] = 110;
                    scene.border(face, rad, s, item.dim(edge), clip);
                }
                if self.hover == id {
                    scene.fill_clipped(
                        face,
                        rad,
                        if self.pressed == id {
                            [0, 0, 0, 55]
                        } else {
                            let mut tint = rgb(fg);
                            tint[3] = 25;
                            tint
                        },
                        clip,
                    );
                }
            } else {
                self.draw_gradient(&item, t, &mut scene, r, radius);
            }
            self.draw_border(&item, t, &mut scene, s);
            if !c.pieces.is_empty() || c.cells.as_ref().is_some_and(|c| c.drawn()) {
                self.draw_pieces(&item, t, text, &mut scene, s);
                continue;
            }
            let mut color = rgb(fg);
            if !item.enabled {
                color[3] = 100
            }
            let size = (self.font(c) * s).min(r.h / 1.4);
            // Text beside a button's edge needs some distance from it.
            let pad = if c.button.is_some() && c.align != Align::Center {
                (10. * s).min(r.w * 0.25)
            } else {
                0.
            };
            let r = Rect::new(r.x + pad, r.y, r.w - 2. * pad, r.h);
            let (whole, room) = (r, Self::icon_room(c) * s);
            let w = (r.w - room).max(0.);
            // The text goes behind the icon and both are aligned together.
            let r = Rect::new(if self.mirrored() { r.x } else { r.x + room }, r.y, w, r.h);
            let image = match c.overflow {
                Overflow::Elide => text.line(&c.text, size, color, r.w),
                Overflow::Fit { minimum } => {
                    // A bounded height may already be below the minimum.
                    let minimum = (minimum * self.text_scale * s).min(size);
                    let height = (minimum * 1.4).ceil() as u32;
                    // Width is proportional to size. Asking first spares the
                    // attempts at sizes that are too small anyway.
                    let spans = text.spans(&c.text, size, &[(0, c.text.len() as u32)]);
                    let width: f32 = spans.iter().map(|s| s.1).sum();
                    let fits = size * r.w >= minimum * width;
                    let fitted = fits.then(|| text.fitted_label(&c.text, size, color, r.w));
                    fitted
                        .flatten()
                        .map(|image| (*image).clone())
                        .filter(|image| image.size().1 >= height)
                        .or_else(|| text.line(&c.text, minimum, color, r.w))
                }
            };
            if c.icon.is_some() {
                let width = image.as_ref().map_or(0., |i| i.size().0 as f32);
                self.draw_icon(&item, &mut scene, whole, width, color, s);
            }
            if let Some(image) = image {
                let (w, h) = image.size();
                scene.blit(
                    r.x + (r.w - w as f32) * self.offset(c.align),
                    r.y + (r.h - h as f32) * 0.5,
                    image,
                    clip,
                );
            }
        }
        if let Some((_, r, clip, color)) = outline {
            ring(&mut scene, r, clip, color);
        }
        scene
    }
    /// Whether a control stands on a panel in the color of controls.
    fn is_on_surface(&self, slot: Slot, t: &Theme) -> bool {
        let mut above = self.controls.path(slot).skip(1);
        let panel = above.find_map(|s| self.controls.content(s).panel);
        let behind = panel.map_or(rgb(t.background), |p| p.0.resolve(t));
        behind == rgb(t.surface)
    }
    /// Size of the text of a control in logical pixels.
    fn font(&self, c: &Control) -> f32 {
        c.size * self.text_scale
    }
    pub fn text_scale(&self) -> f32 {
        self.text_scale
    }
    /// Enlarge the text of all controls, for example as far as the user chose
    /// in the system settings. Controls that a layout measures grow with it.
    /// Sizes and [`Piece`]s that the application gives stay as they are. The
    /// factor is limited to 0.5 to 4. Closes menus.
    ///
    /// ```
    /// # use nativyra_ui::*;
    /// # let mut ui = Ui::default();
    /// assert!(ui.set_text_scale(1.5) && !ui.set_text_scale(1.5));
    /// assert!(!ui.set_text_scale(f32::NAN));
    /// ```
    pub fn set_text_scale(&mut self, scale: f32) -> bool {
        let scale = scale.clamp(0.5, 4.);
        if scale.is_nan() || scale == self.text_scale {
            return false;
        }
        self.close_popups();
        self.hide_tip();
        self.text_scale = scale;
        self.remeasure();
        self.rescale_trees();
        self.painted = None;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use accesskit::{Action, NodeId};
    #[test]
    fn capture_and_disabling() {
        let mut u = Ui::default();
        let id = u.button("Run", Style::Normal);
        u.set_bounds(id, Rect::new(0., 0., 20., 20.));
        u.input(Input::Move(1., 1.));
        assert!(!u.input(Input::Move(5., 5.)).changed);
        u.input(Input::Down);
        u.input(Input::Leave);
        assert_eq!(u.input(Input::Up).activated, None);
        u.input(Input::Move(2., 2.));
        u.input(Input::Down);
        u.set_enabled(id, false);
        assert_eq!(u.input(Input::Up).activated, None);
        assert_eq!(u.access(id.node(), Action::Click).activated, None);
    }
    #[test]
    fn keyboard_and_accessibility() {
        let mut u = Ui::default();
        let a = u.button("+", Style::Secondary);
        u.set_name(a, "Add");
        u.label("Total", 18., Align::Start);
        let b = u.button("=", Style::Accent);
        for id in [a, b] {
            u.set_bounds(id, Rect::new(1., 1., 24., 20.))
        }
        u.input(Input::Tab { reverse: true });
        assert_eq!(u.input(Input::Activate).activated, Some(b));
        u.input(Input::Tab { reverse: false });
        let tree = u.semantics(Viewport::new(100, 80, 1.5).unwrap(), "Test");
        assert_eq!(tree.focus, a.node());
        let node = &tree.nodes[0].1;
        assert_eq!(node.label(), Some("Add"));
        assert_eq!(node.bounds().unwrap().x1, 37.5);
        assert_eq!(u.access(b.node(), Action::Click).activated, Some(b));
        assert_eq!(
            u.access(NodeId(u64::MAX), Action::Click),
            Response::default()
        );
    }

    #[test]
    fn remove_captured_group_and_reject_late_actions() {
        let mut u = Ui::default();
        let bounds = Rect::new(0., 0., 30., 30.);
        let group = u.group(bounds);
        let nested = u.group(bounds.inset(5.));
        let child = u.button("A", Style::Normal);
        let next = u.button("B", Style::Normal);
        u.set_bounds(child, bounds);
        u.set_bounds(next, Rect::new(40., 0., 30., 30.));
        assert!(u.set_parent(nested, Some(group)));
        assert!(u.set_parent(child, Some(nested)));
        assert!(!u.set_parent(group, Some(nested)));
        assert!(!u.set_parent(group, Some(child)));
        let tree = u.semantics(Viewport::new(100, 100, 1.).unwrap(), "");
        assert_eq!(tree.nodes[1].1.children(), &[child.node()]);
        assert_eq!(tree.nodes[2].1.bounds().unwrap().x0, 5.);
        u.input(Input::Move(2., 2.));
        assert_eq!(u.hovered(), None);
        u.input(Input::Move(8., 8.));
        u.input(Input::Down);
        assert_eq!(u.focused(), Some(child));
        assert!(u.remove(group));
        assert_eq!(u.focused(), Some(next));
        assert_eq!(u.hovered(), None);
        let replacement = u.button("C", Style::Accent);
        u.set_bounds(replacement, bounds);
        u.input(Input::Move(8., 8.));
        assert_eq!(u.input(Input::Up).activated, None);
        assert_eq!(u.access(child.node(), Action::Click), Response::default());
        assert!(!u.set_text(child, "late"));
        assert!(!u.remove(group));
        let foreign = Ui::default().button("X", Style::Normal);
        assert!(!u.remove(foreign));
        assert_eq!(u.controls.len(), 2);
    }

    #[test]
    fn incremental_matches_full_with_clipping_focus_and_removal() {
        let mut u = Ui::default();
        let v = Viewport::new(120, 90, 1.25).unwrap();
        let mut text = Text::default();
        let mut pixels = vec![0; 120 * 90];
        let group = u.group(Rect::new(3., 4., 45., 44.));
        let button = u.button("Hi", Style::Normal);
        u.set_bounds(button, Rect::new(0., 0., 60., 35.));
        u.set_parent(button, Some(group));
        for step in 0..7 {
            match step {
                0 => {}
                1 => {
                    u.input(Input::Move(12., 12.));
                    u.input(Input::Down);
                }
                2 => u.set_bounds(button, Rect::new(5.5, 6.5, 50., 31.)),
                3 => u.set_enabled(group, false),
                4 => u.set_style(button, Style::Accent),
                5 => {
                    u.remove(group);
                }
                _ => u.theme = Theme::LIGHT,
            }
            let scene = u.scene(v, &mut text);
            let damage = u.take_damage(v).unwrap();
            if step > 0 && step < 6 {
                assert!(damage.w < 120.);
            }
            assert!(u.take_damage(v).is_none());
            scene.paint(&mut pixels, damage).unwrap();
            let mut full = vec![0; 120 * 90];
            scene.paint(&mut full, scene.bounds()).unwrap();
            assert!(pixels == full, "step {step}");
        }
    }
}
