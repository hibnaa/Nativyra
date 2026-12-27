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
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    Start,
    Center,
    End,
}
struct Control {
    editor: Option<edit::Editor>,
    signal: Option<TextSignal>,
    parent: Option<Id>,
    group: bool,
    text: String,
    name: Option<String>,
    rect: Rect,
    size: f32,
    align: Align,
    button: Option<Style>,
    enabled: bool,
    live: bool,
    pieces: Vec<Piece>,
    kind: Option<Kind>,
    elide: bool,
    tab_stop: bool,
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
    tokens: HashMap<Id, Tokens>,
    signals: HashMap<TextSignal, state::State>,
    controls: HashMap<Id, Control>,
    order: Vec<Id>,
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
            tokens: HashMap::new(),
            controls: HashMap::new(),
            order: Vec::new(),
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
impl Ui {
    pub fn label(&mut self, text: impl Into<String>, size: f32, align: Align) -> Id {
        let id = Id::fresh();
        self.order.push(id);
        self.controls.insert(
            id,
            Control {
                signal: None,
                editor: None,
                group: false,
                parent: None,
                text: text.into(),
                name: None,
                rect: Rect::default(),
                size,
                align,
                button: None,
                enabled: true,
                live: false,
                pieces: Vec::new(),
                kind: None,
                elide: false,
                tab_stop: true,
                panel: None,
                placeholder: None,
            },
        );
        id
    }
    pub fn button(&mut self, text: impl Into<String>, style: Style) -> Id {
        let id = self.label(text, 21., Align::Center);
        self.controls.get_mut(&id).unwrap().button = Some(style);
        id
    }
    pub fn set_name(&mut self, id: Id, name: impl Into<String>) {
        if let Some(c) = self.controls.get_mut(&id) {
            c.name = Some(name.into())
        }
    }
    pub fn set_live(&mut self, id: Id, live: bool) {
        if let Some(c) = self.controls.get_mut(&id) {
            c.live = live
        }
    }
    pub fn resolve(&self, raw: u64) -> Option<Id> {
        self.controls.contains_key(&Id(raw)).then_some(Id(raw))
    }
    pub fn focused(&self) -> Option<Id> {
        self.focus
    }
    pub fn group(&mut self, bounds: Rect) -> Id {
        let id = self.label("", 1., Align::Start);
        let c = self.controls.get_mut(&id).unwrap();
        c.group = true;
        c.rect = bounds;
        id
    }
    /// Walk from the control to its ancestors without recursive tree traversal.
    pub fn path(&self, id: Id) -> impl Iterator<Item = Id> + '_ {
        std::iter::successors(self.resolve(id.0), |id| self.controls[id].parent)
    }
    /// Parent bounds clip descendants. Coordinates remain window-relative.
    pub fn set_parent(&mut self, id: Id, parent: Option<Id>) -> bool {
        if !self.controls.contains_key(&id)
            || parent.is_some_and(|p| {
                !self.controls.get(&p).is_some_and(|c| c.group) || self.path(p).any(|a| a == id)
            })
        {
            return false;
        }
        if self.controls[&id].parent != parent {
            self.controls.get_mut(&id).unwrap().parent = parent;
            self.mark(id);
            self.cancel_subtree(id);
        }
        true
    }
    fn mark(&mut self, id: Id) {
        let Some(c) = self.controls.get(&id) else {
            return;
        };
        Self::include(&mut self.damage, c.rect);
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
    fn cancel_subtree(&mut self, id: Id) {
        if self.hover.is_some_and(|h| self.path(h).any(|a| a == id)) {
            self.hover = None;
        }
        if self.pressed.is_some_and(|h| self.path(h).any(|a| a == id)) {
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
        if !self.controls.contains_key(&id) {
            return false;
        }
        self.set_enabled(id, false);
        self.mark(id);
        let removed: Vec<_> = self
            .order
            .iter()
            .copied()
            .filter(|&child| self.path(child).any(|p| p == id))
            .collect();
        for child in removed {
            self.unbind_text(child);
            self.tokens.remove(&child);
            self.controls.remove(&child);
        }
        self.order.retain(|child| self.controls.contains_key(child));
        if self.modal.is_some_and(|m| !self.controls.contains_key(&m)) {
            self.modal = None;
        }
        true
    }
    pub fn text(&self, id: Id) -> Option<&str> {
        self.controls.get(&id).map(|c| c.text.as_str())
    }
    pub fn set_text(&mut self, id: Id, text: &str) -> bool {
        let Some(c) = self.controls.get_mut(&id) else {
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
        if let Some(c) = self.controls.get_mut(&id)
            && c.button.is_some()
            && c.button != Some(style)
        {
            c.button = Some(style);
            self.mark(id);
        }
    }
    pub fn set_bounds(&mut self, id: Id, rect: Rect) {
        if self.controls.get(&id).is_some_and(|c| c.rect != rect) {
            self.mark(id);
            self.controls.get_mut(&id).unwrap().rect = rect;
            self.mark(id);
            self.cancel_subtree(id);
        }
    }
    pub fn set_enabled(&mut self, id: Id, enabled: bool) {
        if let Some(c) = self.controls.get_mut(&id)
            && c.enabled != enabled
        {
            c.enabled = enabled;
            self.mark(id);
            if !enabled {
                self.cancel_subtree(id)
            }
        }
    }
    fn clip(&self, id: Id) -> Option<Rect> {
        let r = self.controls.get(&id)?.rect;
        if !r.valid() {
            return None;
        }
        self.path(id)
            .skip(1)
            .try_fold(r, |r, p| r.intersect(self.controls[&p].rect))
    }
    fn enabled(&self, id: Id) -> bool {
        self.path(id).all(|p| self.controls[&p].enabled)
    }
    fn interactive(&self, id: Id) -> bool {
        self.controls
            .get(&id)
            .is_some_and(|c| c.button.is_some() || c.editor.is_some())
            && self.enabled(id)
            && self.clip(id).is_some()
            && self.reachable(id)
    }
    fn next_focus(&self, reverse: bool) -> Option<Id> {
        let n = self.order.len();
        let start = self
            .focus
            .and_then(|id| self.order.iter().position(|&x| x == id))
            .unwrap_or(if reverse { 0 } else { n.saturating_sub(1) });
        (1..=n)
            .map(|d| {
                self.order[if reverse {
                    (start + n - d) % n
                } else {
                    (start + d) % n
                }]
            })
            .find(|&id| self.controls[&id].tab_stop && self.interactive(id))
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
                // A panel ends the search without being a target itself.
                self.hover = self
                    .order
                    .iter()
                    .rev()
                    .copied()
                    .find(|&id| {
                        let c = &self.controls[&id];
                        c.rect.contains(x, y)
                            && (c.panel.is_some() || self.interactive(id))
                            && self.clip(id).is_some_and(|r| r.contains(x, y))
                    })
                    .filter(|&id| self.interactive(id))
            }
            Input::Leave => {
                self.hover = None;
                self.pointer = None
            }
            Input::Down | Input::Secondary => {
                outside = self.modal.is_some_and(|m| {
                    let r = self.clip(m).unwrap_or_default();
                    self.pointer.is_none_or(|(x, y)| !r.contains(x, y))
                });
                self.keyboard = false;
                if !outside {
                    // List rows and scroll bars disappear while scrolling,
                    // which would move the focus to an unrelated control.
                    self.focus = self.hover.filter(|id| self.controls[id].tab_stop);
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
            && let Some(editor) = self.controls.get_mut(&id).and_then(|c| c.editor.as_mut())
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
                .filter(|&id| self.interactive(id) && self.controls[&id].button.is_some()),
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
        let field = self.controls[&id].editor.is_some() && self.interactive(id);
        (field && self.set_text(id, &text)).then_some(id)
    }
    pub fn semantics(&self, v: Viewport, title: &str) -> TreeUpdate {
        let root = NodeId(0);
        let mut parent = Node::new(Role::Window);
        parent.set_label(title);
        let mut nodes = Vec::with_capacity(self.controls.len() + 1);
        let mut children: HashMap<Id, Vec<NodeId>> = HashMap::new();
        for &key in &self.order {
            if let Some(p) = self.controls[&key].parent {
                children.entry(p).or_default().push(key.node());
            } else {
                parent.push_child(key.node());
            }
        }
        for &key in &self.order {
            let c = &self.controls[&key];
            let id = key.node();
            let mut node = Node::new(if c.group {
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
                if self.interactive(key) {
                    node.add_action(Action::Click);
                    node.add_action(Action::Focus);
                }
            } else if c.kind.is_some() && c.editor.is_none() && !c.group {
                // Only plain labels are read through their value.
                node.set_label(c.name.as_deref().unwrap_or(&c.text));
            } else {
                node.set_value(c.text.as_str());
                if c.editor.is_some() && self.interactive(key) {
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
            if !self.enabled(key) {
                node.set_disabled()
            }
            let r = self.clip(key).unwrap_or_default().scale(v.scale());
            if !r.valid() {
                node.set_hidden()
            } else {
                node.set_bounds(accesskit::Rect::new(
                    r.x as f64,
                    r.y as f64,
                    (r.x + r.w) as f64,
                    (r.y + r.h) as f64,
                ))
            }
            if let Some(ids) = children.remove(&key) {
                node.set_children(ids);
            }
            nodes.push((id, node));
        }
        nodes.push((root, parent));
        TreeUpdate {
            tree: Some(TreeInfo::new(root)),
            tree_id: TreeId::ROOT,
            nodes,
            focus: self.focus.map_or(root, Id::node),
        }
    }
    pub fn scene(&self, v: Viewport, text: &mut Text) -> Scene {
        let t = self.theme;
        let (width, height) = v.size();
        let mut scene = Scene::new(width, height, t.background);
        let s = v.scale();
        for &key in &self.order {
            let c = &self.controls[&key];
            if c.group && c.panel.is_none() {
                continue;
            }
            let Some(clip) = self.clip(key).map(|r| r.scale(s)) else {
                continue;
            };
            let id = Some(key);
            let r = c.rect.scale(s);
            if clip.intersect(scene.bounds()).is_none() {
                continue;
            }
            if let Some((paint, radius)) = c.panel {
                let color = paint.resolve(&self.theme_for(key).unwrap());
                scene.fill_clipped(r, radius * s, color, clip);
                continue;
            }
            if c.editor.is_some() {
                self.draw_editor(key, text, &mut scene, s, clip);
                continue;
            }
            let t = self.theme_for(key).unwrap();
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
                self.draw_pieces(key, text, &mut scene, s, clip);
                continue;
            }
            let mut color = rgb(fg);
            if !self.enabled(key) {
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
