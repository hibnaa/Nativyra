//! Retained controls for the desktop driver or an embedding host.
mod edit;
mod list;
mod menu;
mod paint;
pub use edit::Edit;
mod route;
mod scroll;
mod state;
mod style;
mod table;
mod tree;
use accesskit::{Action, ActionData, Live, Node, NodeId, Role, TreeId, TreeInfo, TreeUpdate};
pub use list::VirtualList;
pub use menu::{Menu, MenuItem};
use nativyra_core::{Rect, Viewport};
use nativyra_render::{Scene, Text, rgb};
pub use paint::{Cursor, Ink, Kind, Paint, Piece};
pub use route::{Activation, Phase, Propagation};
pub use scroll::Scrollbar;
pub use state::TextSignal;
pub use style::Tokens;
pub use table::{Column, RowContent, Step, Table, TableEvent};
use tree::{IdMap, Key, Node as Entry, ROOT, Slot, Tree};

use std::{
    collections::HashMap,
    sync::atomic::{AtomicU64, Ordering},
};

/// Process-wide generation, independent of storage and traversal order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Id(u64);
impl Id {
    fn fresh() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        Self(
            NEXT.try_update(Ordering::Relaxed, Ordering::Relaxed, |n| n.checked_add(1))
                .expect("exhausted control identities"),
        )
    }
    fn node(self) -> NodeId {
        NodeId(self.0)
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
#[derive(Clone, Copy, PartialEq)]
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
    editor: Option<edit::Editor>,
    signal: Option<TextSignal>,
    text: String,
    name: Option<String>,
    size: f32,
    align: Align,
    button: Option<Style>,
    live: bool,
    pieces: Vec<Piece>,
    kind: Option<Kind>,
    elide: bool,
    panel: Option<(Paint, f32)>,
    placeholder: Option<String>,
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
    damage: Rect,
    painted: Option<(Viewport, Theme)>,
    hover: Option<Id>,
    pressed: Option<Id>,
    focus: Option<Id>,
    /// Focus was last moved by keyboard, so show where it is.
    keyboard: bool,
    modal: Option<Id>,
    pointer: Option<(f32, f32)>,
    copied: Option<String>,
    pub theme: Theme,
}
impl Default for Ui {
    fn default() -> Self {
        Self {
            signals: HashMap::new(),
            tokens: IdMap::default(),
            controls: Tree::default(),
            damage: Rect::default(),
            painted: None,
            hover: None,
            pressed: None,
            focus: None,
            keyboard: false,
            modal: None,
            pointer: None,
            copied: None,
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
}
impl Inherited {
    /// Add one control. The clip is None when nothing of it is visible.
    fn enter(self, node: &Entry, modal: Option<Id>) -> (Option<Rect>, Self) {
        let clip = match self.clip {
            Some(outer) => node.rect.intersect(outer),
            None => node.rect.valid().then_some(node.rect),
        };
        let inner = Self {
            // An empty rectangle keeps everything below it hidden.
            clip: Some(clip.unwrap_or_default()),
            enabled: self.enabled && node.enabled,
            reachable: self.reachable || modal == Some(node.id),
        };
        (clip, inner)
    }
}
/// One visible control, ready to paint.
struct Painted {
    key: Key,
    slot: Slot,
    /// Index of its resolved theme.
    theme: u32,
    enabled: bool,
    /// Physical pixels.
    clip: Rect,
}

impl Ui {
    fn insert(&mut self, text: String, size: f32, align: Align) -> Slot {
        self.controls.insert(Control {
            text,
            size,
            align,
            ..Default::default()
        })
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
        if let Some(c) = self.control_mut(id) {
            c.name = Some(name.into())
        }
    }
    pub fn set_live(&mut self, id: Id, live: bool) {
        if let Some(c) = self.control_mut(id) {
            c.live = live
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
        if self.controls.node(slot).parent != target {
            self.controls.set_parent(slot, target);
            self.mark(id);
            self.cancel_subtree(slot);
        }
        true
    }
    fn mark(&mut self, id: Id) {
        if let Some(slot) = self.slot(id) {
            Self::include(&mut self.damage, self.controls.node(slot).rect);
        }
    }
    fn include(damage: &mut Rect, r: Rect) {
        if !r.valid() {
            return;
        }
        let d = *damage;
        *damage = if d.valid() {
            let (x, y) = (d.x.min(r.x), d.y.min(r.y));
            Rect::new(
                x,
                y,
                (d.x + d.w).max(r.x + r.w) - x,
                (d.y + d.h).max(r.y + r.h) - y,
            )
        } else {
            r
        };
    }
    /// Consume physical damage once for a persistent framebuffer. A new
    /// viewport or palette always requires full repaint.
    pub fn take_damage(&mut self, v: Viewport) -> Option<Rect> {
        let damage = std::mem::take(&mut self.damage);
        if self.painted.replace((v, self.theme)) != Some((v, self.theme)) {
            return Some(Rect::new(0., 0., v.size().0 as f32, v.size().1 as f32));
        }
        damage
            .scale(v.scale())
            .intersect(v.bounds().scale(v.scale()))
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
        let Self {
            controls,
            tokens,
            modal,
            ..
        } = self;
        controls.remove(slot, |id| {
            tokens.remove(&id);
            if *modal == Some(id) {
                *modal = None;
            }
        });
        true
    }
    pub fn text(&self, id: Id) -> Option<&str> {
        self.slot(id)
            .map(|s| self.controls.content(s).text.as_str())
    }
    pub fn set_text(&mut self, id: Id, text: &str) -> bool {
        let Some(c) = self.control_mut(id) else {
            return false;
        };
        if c.editor.is_some() && !edit::valid(text) {
            return false;
        }
        if let Some(signal) = c.signal {
            return self.publish([(signal, text)]).unwrap_or(false);
        }
        if c.text == text {
            return false;
        }
        text.clone_into(&mut c.text);
        if c.editor.is_some() {
            c.editor = Some(edit::Editor::end(text.len()))
        }
        self.mark(id);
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
    pub fn set_bounds(&mut self, id: Id, rect: Rect) {
        let Some(slot) = self.slot(id) else { return };
        let old = std::mem::replace(&mut self.controls.node_mut(slot).rect, rect);
        if old != rect {
            Self::include(&mut self.damage, old);
            Self::include(&mut self.damage, rect);
            self.cancel_subtree(slot);
        }
    }
    pub fn set_enabled(&mut self, id: Id, enabled: bool) {
        let Some(slot) = self.slot(id) else { return };
        let node = self.controls.node_mut(slot);
        if std::mem::replace(&mut node.enabled, enabled) != enabled {
            self.mark(id);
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
            && self.clip(slot).is_some()
            && self.reachable(slot)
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
                let reachable = reachable || self.modal == Some(node.id);
                let target = node.target && enabled && reachable;
                if (target || node.panel) && top.is_none_or(|(key, _)| key < node.key) {
                    top = Some((node.key, target.then_some(node.id)));
                }
                Some((enabled, reachable))
            });
        top?.1
    }
    pub fn hovered(&self) -> Option<Id> {
        self.hover
    }
    pub fn input(&mut self, input: Input) -> Response {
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
                outside = self.modal.is_some_and(|m| {
                    let r = self.slot(m).and_then(|s| self.clip(s)).unwrap_or_default();
                    self.pointer.is_none_or(|(x, y)| !r.contains(x, y))
                });
                self.keyboard = false;
                if !outside {
                    // List rows and scroll bars disappear while scrolling,
                    // which would move the focus to an unrelated control.
                    self.focus = self.hover.filter(|&id| {
                        self.slot(id)
                            .is_some_and(|s| self.controls.node(s).tab_stop)
                    });
                }
                if matches!(input, Input::Down) {
                    self.pressed = self.hover;
                } else {
                    secondary = self.hover;
                }
            }
            Input::Up => {
                if self.pressed == self.hover {
                    activated = self.pressed
                }
                self.pressed = None;
            }
            Input::Cancel => {
                self.hover = None;
                self.pressed = None
            }
            Input::Tab { reverse } => {
                self.keyboard = true;
                self.focus = self.next_focus(reverse);
            }
            Input::Activate => activated = self.focus,
            Input::Focus(id) => {
                if self.interactive(id) {
                    self.focus = Some(id)
                }
            }
            Input::Click(id) => {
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
        if shown != self.keyboard
            && let Some(id) = self.focus
        {
            self.mark(id);
        }
        Response {
            secondary,
            outside,
            changed: cancelled
                || shown != self.keyboard
                || before != (self.focus, self.hover, self.pressed),
            activated: activated
                .filter(|&id| self.interactive(id) && self.control(id).button.is_some()),
        }
    }
    pub fn access(&mut self, target: NodeId, action: Action) -> Response {
        let Some(id) = self.resolve(target.0) else {
            return Response::default();
        };
        match action {
            Action::Click => self.input(Input::Click(id)),
            Action::Focus => self.input(Input::Focus(id)),
            _ => Response::default(),
        }
    }
    /// Apply a text value set by assistive technology. Returns the field when
    /// its text changed.
    pub fn access_value(&mut self, target: NodeId, data: Option<ActionData>) -> Option<Id> {
        let id = self.resolve(target.0)?;
        let Some(ActionData::Value(text)) = data else {
            return None;
        };
        let field = self.control(id).editor.is_some() && self.interactive(id);
        (field && self.set_text(id, &text)).then_some(id)
    }
    pub fn semantics(&self, v: Viewport, title: &str) -> TreeUpdate {
        let root = NodeId(0);
        let mut parent = Node::new(Role::Window);
        parent.set_label(title);
        parent.set_children(self.child_nodes(ROOT));
        let mut states = vec![None; self.controls.capacity()];
        self.controls
            .walk(ROOT, self.outermost(), |slot, node, outer| {
                let (clip, inner) = outer.enter(node, self.modal);
                states[slot as usize] = Some((clip, inner));
                Some(inner)
            });
        let mut nodes = Vec::with_capacity(self.controls.len() + 1);
        let mut at = self.controls.node(ROOT).after;
        while at != ROOT {
            let (clip, state) = states[at as usize].expect("every control is in the tree");
            nodes.push(self.semantic_node(at, clip, state, v.scale()));
            at = self.controls.node(at).after;
        }
        nodes.push((root, parent));
        TreeUpdate {
            tree: Some(TreeInfo::new(root)),
            tree_id: TreeId::ROOT,
            nodes,
            focus: self.focus.map_or(root, Id::node),
        }
    }
    fn outermost(&self) -> Inherited {
        Inherited {
            clip: None,
            enabled: true,
            reachable: self.modal.is_none(),
        }
    }
    fn child_nodes(&self, slot: Slot) -> Vec<NodeId> {
        let children = self.controls.children(slot);
        children.into_iter().map(|s| self.id(s).node()).collect()
    }
    fn semantic_node(
        &self,
        slot: Slot,
        clip: Option<Rect>,
        state: Inherited,
        scale: f32,
    ) -> (NodeId, Node) {
        let entry = self.controls.node(slot);
        let c = self.controls.content(slot);
        let interactive = entry.target && state.enabled && state.reachable && clip.is_some();
        let mut node = Node::new(if entry.group {
            Role::Group
        } else if c.editor.is_some() {
            Role::TextInput
        } else if c.button.is_some() {
            Role::Button
        } else {
            Role::Label
        });
        match c.kind {
            None => {}
            Some(Kind::Heading) => node.set_role(Role::Heading),
            Some(Kind::MenuItem) => node.set_role(Role::MenuItem),
            Some(Kind::Image) => node.set_role(Role::Image),
            Some(Kind::Tab { selected }) => {
                node.set_role(Role::Tab);
                node.set_selected(selected);
            }
            Some(Kind::Row { selected }) => {
                node.set_role(Role::ListItem);
                node.set_selected(selected);
            }
            Some(Kind::Toggle(on)) => {
                node.set_role(Role::CheckBox);
                node.set_toggled(on.into());
            }
            Some(Kind::Progress(v) | Kind::ScrollBar(v)) => {
                node.set_role(if matches!(c.kind, Some(Kind::Progress(_))) {
                    Role::ProgressIndicator
                } else {
                    Role::ScrollBar
                });
                node.set_min_numeric_value(0.);
                node.set_max_numeric_value(100.);
                node.set_numeric_value(v * 100.);
            }
        }
        if c.button.is_some() {
            node.set_label(c.name.as_deref().unwrap_or(&c.text));
            if interactive {
                node.add_action(Action::Click);
                node.add_action(Action::Focus);
            }
        } else if c.kind.is_some() && c.editor.is_none() && !entry.group {
            // Only plain labels are read through their value.
            node.set_label(c.name.as_deref().unwrap_or(&c.text));
        } else {
            node.set_value(c.text.as_str());
            if c.editor.is_some() && interactive {
                node.add_action(Action::Focus);
                node.add_action(Action::SetValue);
            }
            if let Some(name) = &c.name {
                node.set_label(name.as_str())
            }
        }
        if c.live {
            node.set_live(Live::Polite)
        }
        if !state.enabled {
            node.set_disabled()
        }
        match clip.map(|r| r.scale(scale)).filter(|r| r.valid()) {
            None => node.set_hidden(),
            Some(r) => node.set_bounds(accesskit::Rect::new(
                r.x as f64,
                r.y as f64,
                (r.x + r.w) as f64,
                (r.y + r.h) as f64,
            )),
        }
        if !entry.leaf() {
            node.set_children(self.child_nodes(slot));
        }
        (entry.id.node(), node)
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
                let (clip, inner) = outer.enter(node, self.modal);
                let clip = clip?.scale(scale);
                clip.intersect(screen)?;
                let mut theme: u32 = theme;
                if !self.tokens.is_empty()
                    && let Some(tokens) = self.tokens.get(&node.id)
                {
                    let resolved = tokens.over(&themes[theme as usize]);
                    theme = themes.len() as u32;
                    themes.push(resolved);
                }
                if !node.group || node.panel {
                    sorted &= painted.last().is_none_or(|last| last.key < node.key);
                    painted.push(Painted {
                        key: node.key,
                        slot,
                        theme,
                        enabled: inner.enabled,
                        clip,
                    });
                }
                Some((inner, theme))
            });
        if !sorted {
            painted.sort_unstable_by_key(|p| p.key);
        }
        (painted, themes)
    }
    pub fn scene(&self, v: Viewport, text: &mut Text) -> Scene {
        let t = self.theme;
        let (width, height) = v.size();
        let mut scene = Scene::new(width, height, t.background);
        let s = v.scale();
        let (painted, themes) = self.painted(s, scene.bounds());
        for item in painted {
            let c = self.controls.content(item.slot);
            let node = self.controls.node(item.slot);
            let t = &themes[item.theme as usize];
            let (id, clip) = (Some(node.id), item.clip);
            let r = node.rect.scale(s);
            if let Some((paint, radius)) = c.panel {
                let color = paint.resolve(t);
                scene.fill_clipped(r, radius * s, color, clip);
                continue;
            }
            if c.editor.is_some() {
                self.draw_editor(&item, t, text, &mut scene, s);
                continue;
            }
            let mut fg = t.foreground;
            if let Some(style) = c.button {
                let bg = match style {
                    Style::Normal => t.surface,
                    Style::Secondary => t.secondary,
                    Style::Accent => {
                        fg = t.on_accent;
                        t.accent
                    }
                    Style::Flat => t.accent,
                };
                let mut bg = rgb(bg);
                if style == Style::Flat {
                    bg[3] = match c.kind {
                        Some(Kind::Tab { selected: true } | Kind::Row { selected: true }) => 60,
                        _ => 0,
                    };
                }
                let mut rad = t.radius * s;
                let mut face = r;
                if self.focus == id && self.keyboard {
                    let mut ring = rgb(t.focus);
                    if style == Style::Flat {
                        // Nothing opaque covers the inside of the ring.
                        ring[3] = 110;
                    }
                    scene.fill_clipped(r, rad, ring, clip);
                    face = r.inset(2. * s);
                    rad -= 2. * s;
                }
                if bg[3] > 0 {
                    scene.fill_clipped(face, rad, bg, clip);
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
            }
            if !c.pieces.is_empty() {
                self.draw_pieces(&item, t, text, &mut scene, s);
                continue;
            }
            let mut color = rgb(fg);
            if !item.enabled {
                color[3] = 100
            }
            let size = (c.size * s).min(r.h / 1.4);
            // Text beside a button's edge needs some distance from it.
            let pad = if c.button.is_some() && c.align != Align::Center {
                (10. * s).min(r.w * 0.25)
            } else {
                0.
            };
            let r = Rect::new(r.x + pad, r.y, r.w - 2. * pad, r.h);
            let image = if c.elide {
                text.elided_label(&c.text, size, color, r.w)
            } else {
                text.fitted_label(&c.text, size, color, r.w)
            };
            if let Some(image) = image {
                let (w, h) = image.size();
                scene.blit(
                    r.x + (r.w - w as f32) * c.align.offset(),
                    r.y + (r.h - h as f32) * 0.5,
                    image,
                    clip,
                );
            }
        }
        scene
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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
