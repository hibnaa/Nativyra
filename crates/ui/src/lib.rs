//! Retained controls for the desktop driver or an embedding host.
use accesskit::{Action, Live, Node, NodeId, Role, TreeId, TreeInfo, TreeUpdate};
use nativyra_core::{Rect, Viewport};
use nativyra_render::{Scene, Text, rgb};

/// Append-only identity scoped to one Ui.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Id(usize);
impl Id {
    fn node(self) -> NodeId {
        NodeId(self.0 as u64 + 1)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    Normal,
    Secondary,
    Accent,
}
#[derive(Clone, Copy)]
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
    text: String,
    name: Option<String>,
    rect: Rect,
    size: f32,
    align: Align,
    button: Option<Style>,
    enabled: bool,
    live: bool,
}
pub enum Input {
    Move(f32, f32),
    Leave,
    Down,
    Up,
    Cancel,
    Tab { reverse: bool },
    Activate,
    Focus(Id),
    Click(Id),
}
#[derive(Default, Debug, PartialEq)]
pub struct Response {
    pub changed: bool,
    pub activated: Option<Id>,
}

pub struct Ui {
    controls: Vec<Control>,
    hover: Option<Id>,
    pressed: Option<Id>,
    focus: Option<Id>,
    pub theme: Theme,
}
impl Default for Ui {
    fn default() -> Self {
        Self {
            controls: Vec::new(),
            hover: None,
            pressed: None,
            focus: None,
            theme: Theme::DARK,
        }
    }
}
impl Ui {
    pub fn label(&mut self, text: impl Into<String>, size: f32, align: Align) -> Id {
        let id = Id(self.controls.len());
        self.controls.push(Control {
            text: text.into(),
            name: None,
            rect: Rect::default(),
            size,
            align,
            button: None,
            enabled: true,
            live: false,
        });
        id
    }
    pub fn button(&mut self, text: impl Into<String>, style: Style) -> Id {
        let id = self.label(text, 21., Align::Center);
        self.controls[id.0].button = Some(style);
        id
    }
    pub fn set_name(&mut self, id: Id, name: impl Into<String>) {
        if let Some(c) = self.controls.get_mut(id.0) {
            c.name = Some(name.into())
        }
    }
    pub fn set_live(&mut self, id: Id, live: bool) {
        if let Some(c) = self.controls.get_mut(id.0) {
            c.live = live
        }
    }
    pub fn set_text(&mut self, id: Id, text: &str) -> bool {
        let Some(c) = self.controls.get_mut(id.0) else {
            return false;
        };
        if c.text == text {
            return false;
        }
        text.clone_into(&mut c.text);
        true
    }
    pub fn set_bounds(&mut self, id: Id, rect: Rect) {
        if let Some(c) = self.controls.get_mut(id.0) {
            c.rect = rect
        }
    }
    pub fn set_enabled(&mut self, id: Id, enabled: bool) {
        if let Some(c) = self.controls.get_mut(id.0) {
            c.enabled = enabled
        }
        if !enabled {
            for target in [&mut self.focus, &mut self.hover, &mut self.pressed] {
                if *target == Some(id) {
                    *target = None
                }
            }
        }
    }
    fn interactive(&self, id: Id) -> bool {
        self.controls
            .get(id.0)
            .is_some_and(|c| c.enabled && c.button.is_some() && c.rect.valid())
    }
    pub fn hovered(&self) -> Option<Id> {
        self.hover
    }
    pub fn input(&mut self, input: Input) -> Response {
        let before = (self.focus, self.hover, self.pressed);
        let mut activated = None;
        match input {
            Input::Move(x, y) => {
                self.hover = (0..self.controls.len())
                    .rev()
                    .map(Id)
                    .find(|&id| self.interactive(id) && self.controls[id.0].rect.contains(x, y))
            }
            Input::Leave => self.hover = None,
            Input::Down => {
                self.pressed = self.hover;
                self.focus = self.hover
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
                let n = self.controls.len();
                let start = self
                    .focus
                    .map_or(if reverse { 0 } else { n.saturating_sub(1) }, |id| id.0);
                self.focus = (1..=n)
                    .map(|d| {
                        Id(if reverse {
                            (start + n - d) % n
                        } else {
                            (start + d) % n
                        })
                    })
                    .find(|&id| self.interactive(id));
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
        Response {
            changed: before != (self.focus, self.hover, self.pressed),
            activated: activated.filter(|&id| self.interactive(id)),
        }
    }
    pub fn access(&mut self, target: NodeId, action: Action) -> Response {
        let Some(index) = target
            .0
            .checked_sub(1)
            .and_then(|v| usize::try_from(v).ok())
        else {
            return Response::default();
        };
        match action {
            Action::Click => self.input(Input::Click(Id(index))),
            Action::Focus => self.input(Input::Focus(Id(index))),
            _ => Response::default(),
        }
    }
    pub fn semantics(&self, v: Viewport, title: &str) -> TreeUpdate {
        let root = NodeId(0);
        let mut parent = Node::new(Role::Window);
        parent.set_label(title);
        let mut nodes = Vec::with_capacity(self.controls.len() + 1);
        for (i, c) in self.controls.iter().enumerate() {
            let id = Id(i).node();
            let mut node = Node::new(if c.button.is_some() {
                Role::Button
            } else {
                Role::Label
            });
            if c.button.is_some() {
                node.set_label(c.name.as_deref().unwrap_or(&c.text));
                if self.interactive(Id(i)) {
                    node.add_action(Action::Click);
                    node.add_action(Action::Focus);
                }
            } else {
                node.set_value(c.text.as_str());
                if let Some(name) = &c.name {
                    node.set_label(name.as_str())
                }
            }
            if c.live {
                node.set_live(Live::Polite)
            }
            if !c.enabled {
                node.set_disabled()
            }
            let r = c.rect.scale(v.scale());
            if r.valid() {
                node.set_bounds(accesskit::Rect::new(
                    r.x as f64,
                    r.y as f64,
                    (r.x + r.w) as f64,
                    (r.y + r.h) as f64,
                ))
            }
            parent.push_child(id);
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
        for (i, c) in self.controls.iter().enumerate() {
            let id = Some(Id(i));
            let r = c.rect.scale(s);
            if r.intersect(scene.bounds()).is_none() {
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
                };
                let mut rad = t.radius * s;
                let mut face = r;
                if self.focus == id {
                    scene.fill(r, rad, rgb(t.focus));
                    face = r.inset(2. * s);
                    rad -= 2. * s;
                }
                scene.fill(face, rad, rgb(bg));
                if self.hover == id {
                    scene.fill(
                        face,
                        rad,
                        if self.pressed == id {
                            [0, 0, 0, 55]
                        } else {
                            let mut tint = rgb(fg);
                            tint[3] = 25;
                            tint
                        },
                    );
                }
            }
            let mut color = rgb(fg);
            if !c.enabled {
                color[3] = 100
            }
            let size = (c.size * s).min(r.h / 1.4);
            if let Some(image) = text.fitted_label(&c.text, size, color, r.w) {
                let (w, h) = image.size();
                let offset = match c.align {
                    Align::Start => 0.,
                    Align::Center => 0.5,
                    Align::End => 1.,
                };
                scene.blit(
                    r.x + (r.w - w as f32) * offset,
                    r.y + (r.h - h as f32) * 0.5,
                    image,
                    r,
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
}
