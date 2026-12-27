//! Seeded random operations against the public API. A failure names its seed
//! and step, and the same seed always replays the same operations.
use nativyra_core::{Rect, Viewport};
use nativyra_render::Text;
use nativyra_ui::*;

struct Rng(u64);
impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: usize) -> usize {
        ((self.next() >> 32) % n as u64) as usize
    }
    fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * (self.next() >> 40) as f32 / (1 << 24) as f32
    }
    fn flip(&mut self) -> bool {
        self.below(2) == 0
    }
    fn pick<T: Copy>(&mut self, all: &[T]) -> T {
        all[self.below(all.len())]
    }
}

/// Paints only reported damage into a persistent buffer, like a host.
struct Host {
    ui: Ui,
    text: Text,
    pixels: Vec<u32>,
    v: Viewport,
}
impl Host {
    fn new(text: Text, v: Viewport) -> Self {
        let pixels = vec![0; (v.size().0 * v.size().1) as usize];
        Self {
            ui: Ui::default(),
            text,
            pixels,
            v,
        }
    }
    fn frame(&mut self, what: impl std::fmt::Display) {
        let scene = self.ui.scene(self.v, &mut self.text);
        if let Some(damage) = self.ui.take_damage(self.v) {
            scene.paint(&mut self.pixels, damage).unwrap();
        }
        let mut full = vec![0; self.pixels.len()];
        scene.paint(&mut full, scene.bounds()).unwrap();
        let stale = self.pixels.iter().zip(&full).filter(|(a, b)| a != b);
        assert_eq!(stale.count(), 0, "stale pixels after {what}");
    }
    fn resize(&mut self, v: Viewport) {
        if self.v != v {
            self.v = v;
            self.pixels = vec![0; (v.size().0 * v.size().1) as usize];
        }
    }
}

#[test]
fn modal_repaints_the_control_it_stops_hovering() {
    let v = Viewport::new(200, 100, 1.).unwrap();
    let mut h = Host::new(Text::default(), v);
    let row = h.ui.button("", Style::Normal);
    h.ui.set_bounds(row, Rect::new(0., 0., 200., 40.));
    h.ui.input(Input::Move(10., 10.));
    h.frame("hover");
    let panel =
        h.ui.panel(Rect::new(150., 60., 40., 30.), Paint::ACCENT, 0.);
    h.ui.set_modal(Some(panel));
    h.frame("set_modal");
}

#[test]
fn incremental_painting_equals_full_painting() {
    let views = [(240, 160, 1.25), (200, 170, 1.), (260, 150, 1.6)];
    let view = |i: usize| Viewport::new(views[i].0, views[i].1, views[i].2).unwrap();
    let mut text = Text::default();
    for seed in 1..=150 {
        let mut r = Rng::new(seed);
        let mut h = Host::new(text, view(0));
        let mut ids: Vec<Id> = Vec::new();
        let mut menu = Menu::default();
        let mut list = VirtualList::new(&mut h.ui, 14., 1).unwrap();
        if r.flip() {
            list = list.with_style(Style::Flat);
        }
        let (mut place, mut offset, mut count) = (Rect::new(100., 20., 60., 70.), 0., 40);
        h.frame("start");
        for step in 0..80 {
            let rect = Rect::new(
                r.range(-20., 170.),
                r.range(-20., 110.),
                r.range(0., 90.),
                r.range(0., 50.),
            );
            let ui = &mut h.ui;
            let id = (!ids.is_empty()).then(|| ids[r.below(ids.len())]);
            let op = match (r.below(25), id) {
                (0, _) | (_, None) => {
                    let id = match r.below(5) {
                        0 => ui.label("Label", 14., Align::Start),
                        1 => ui.group(rect),
                        2 => ui.text_input("text").unwrap(),
                        3 => ui.panel(rect, Paint(Ink::Surface, 200), 3.),
                        _ => ui.button("Btn", r.pick(&[Style::Normal, Style::Flat, Style::Accent])),
                    };
                    ui.set_bounds(id, rect);
                    ids.push(id);
                    "create"
                }
                (1..=3, _) => {
                    ui.input(Input::Move(r.range(0., 190.), r.range(0., 128.)));
                    "move"
                }
                (4, _) => {
                    ui.input(if r.below(4) == 0 {
                        Input::Secondary
                    } else {
                        Input::Down
                    });
                    "press"
                }
                (5, _) => {
                    ui.input(Input::Up);
                    "release"
                }
                (6, Some(i)) => {
                    ui.set_bounds(i, rect);
                    "set_bounds"
                }
                (7, Some(i)) => {
                    ui.set_text(i, r.pick(&["a", "longer text", ""]));
                    "set_text"
                }
                (8, Some(i)) => {
                    let id = if r.below(3) == 0 {
                        let rows: Vec<Id> = list.rows().map(|(_, id)| id).collect();
                        if rows.is_empty() { i } else { r.pick(&rows) }
                    } else {
                        i
                    };
                    ui.set_enabled(id, r.flip());
                    "set_enabled"
                }
                (9, Some(i)) => {
                    let parent = ids[r.below(ids.len())];
                    ui.set_parent(i, (r.below(4) > 0).then_some(parent));
                    "set_parent"
                }
                (10, Some(i)) => {
                    ui.remove(i);
                    ids.retain(|&x| ui.resolve(x.raw()).is_some());
                    "remove"
                }
                (11, Some(i)) => {
                    let on = r.flip();
                    ui.set_modal(on.then_some(i));
                    "set_modal"
                }
                (12, _) => {
                    ui.input(Input::Tab { reverse: r.flip() });
                    "tab"
                }
                (13, Some(i)) => {
                    let tokens = Tokens {
                        surface: Some(r.next() as u32 & 0xffffff),
                        ..Default::default()
                    };
                    ui.set_tokens(i, tokens);
                    "set_tokens"
                }
                (14 | 15, _) => {
                    let edit = match r.below(6) {
                        0 => Edit::Insert("x"),
                        1 => Edit::Left,
                        2 => Edit::SelectAll,
                        3 => Edit::Backspace,
                        4 => Edit::Preedit("ab", None),
                        _ => Edit::Cancel,
                    };
                    ui.edit(edit, r.flip());
                    "edit"
                }
                (16, _) => {
                    let window = h.v.bounds();
                    let items = [MenuItem::new("A").checked(true), MenuItem::new("B")];
                    menu.open(ui, &items, (rect.x, rect.y), 80., window);
                    "menu open"
                }
                (17, _) => {
                    menu.close(ui);
                    "menu close"
                }
                (18, _) => {
                    let input = r.pick(&[0, 1]);
                    ui.input(
                        [Input::Leave, Input::Cancel]
                            .into_iter()
                            .nth(input)
                            .unwrap(),
                    );
                    "leave"
                }
                (19, Some(i)) => {
                    ui.set_style(i, r.pick(&[Style::Normal, Style::Flat]));
                    "set_style"
                }
                (20, Some(i)) => {
                    ui.input(if r.flip() {
                        Input::Focus(i)
                    } else {
                        Input::Click(i)
                    });
                    "focus"
                }
                (21, _) => {
                    ui.theme = r.pick(&[Theme::DARK, Theme::LIGHT, Theme::CONTRAST]);
                    "theme"
                }
                (22, _) => {
                    h.resize(view(r.below(views.len())));
                    "resize"
                }
                (23, _) => {
                    ui.caret_at(&mut h.text, h.v, r.range(0., 190.), r.flip());
                    "caret_at"
                }
                (_, Some(i)) => {
                    match r.below(5) {
                        0 => count = r.pick(&[0, 2, 40]),
                        1 => place = rect,
                        2 => {
                            ui.set_parent(list.group(), Some(i));
                        }
                        _ => offset = f64::from(r.range(0., 500.)),
                    }
                    list.show(ui, place, count, offset, |i, s| *s = format!("Row {i}"));
                    "list"
                }
            };
            h.frame(format_args!("{op}, seed {seed}, step {step}"));
            h.ui.semantics(h.v, "");
        }
        text = h.text;
    }
}

/// The original storage: one creation-ordered vector and plain linear scans.
/// Paint, hit and tab order are defined by it.
mod reference {
    use super::*;
    use std::collections::HashMap;

    #[derive(Clone)]
    pub struct Control {
        pub parent: Option<Id>,
        pub group: bool,
        pub panel: bool,
        pub row: bool,
        pub rect: Rect,
        pub enabled: bool,
        pub color: u32,
    }
    #[derive(Default)]
    pub struct Model {
        pub controls: HashMap<Id, Control>,
        pub order: Vec<Id>,
        pub hover: Option<Id>,
        pub pressed: Option<Id>,
        pub focus: Option<Id>,
        pub modal: Option<Id>,
    }
    impl Model {
        fn path(&self, id: Id) -> impl Iterator<Item = Id> + '_ {
            std::iter::successors(Some(id), |id| self.controls[id].parent)
        }
        pub fn clip(&self, id: Id) -> Option<Rect> {
            let r = self.controls[&id].rect;
            if !r.valid() {
                return None;
            }
            self.path(id)
                .skip(1)
                .try_fold(r, |r, p| r.intersect(self.controls[&p].rect))
        }
        pub fn enabled(&self, id: Id) -> bool {
            self.path(id).all(|p| self.controls[&p].enabled)
        }
        pub fn interactive(&self, id: Id) -> bool {
            !self.controls[&id].group
                && self.enabled(id)
                && self.clip(id).is_some()
                && self.modal.is_none_or(|m| self.path(id).any(|a| a == m))
        }
        fn next_focus(&self, reverse: bool) -> Option<Id> {
            let n = self.order.len();
            let start = self
                .focus
                .and_then(|id| self.order.iter().position(|&x| x == id))
                .unwrap_or(if reverse { 0 } else { n.saturating_sub(1) });
            (1..=n)
                .map(|d| self.order[(if reverse { start + n - d } else { start + d }) % n])
                .find(|id| !self.controls[id].row && self.interactive(*id))
        }
        fn cancel(&mut self, id: Id) {
            if self.hover.is_some_and(|h| self.path(h).any(|a| a == id)) {
                self.hover = None;
            }
            if self.pressed.is_some_and(|h| self.path(h).any(|a| a == id)) {
                self.pressed = None;
            }
            if self.focus.is_some_and(|f| !self.interactive(f)) {
                self.focus = self.next_focus(false);
            }
        }
        pub fn set_parent(&mut self, id: Id, parent: Option<Id>) -> bool {
            if parent.is_some_and(|p| !self.controls[&p].group || self.path(p).any(|a| a == id)) {
                return false;
            }
            if self.controls[&id].parent != parent {
                self.controls.get_mut(&id).unwrap().parent = parent;
                self.cancel(id);
            }
            true
        }
        pub fn set_enabled(&mut self, id: Id, enabled: bool) {
            let c = self.controls.get_mut(&id).unwrap();
            if std::mem::replace(&mut c.enabled, enabled) && !enabled {
                self.cancel(id);
            }
        }
        pub fn set_bounds(&mut self, id: Id, rect: Rect) {
            let c = self.controls.get_mut(&id).unwrap();
            if std::mem::replace(&mut c.rect, rect) != rect {
                self.cancel(id);
            }
        }
        pub fn remove(&mut self, id: Id) {
            self.set_enabled(id, false);
            let gone = |child: &Id| self.path(*child).any(|p| p == id);
            let removed: Vec<Id> = self.order.iter().copied().filter(gone).collect();
            for child in removed {
                self.controls.remove(&child);
            }
            self.order.retain(|child| self.controls.contains_key(child));
            self.modal = self.modal.filter(|m| self.controls.contains_key(m));
        }
        pub fn set_modal(&mut self, group: Option<Id>) {
            if group.is_none_or(|g| self.controls[&g].group) {
                self.modal = group;
                self.hover = None;
                self.pressed = None;
                self.focus = self.focus.filter(|&f| self.interactive(f));
            }
        }
        pub fn hit(&mut self, x: f32, y: f32) {
            let over = |id: &Id| {
                (self.controls[id].panel || self.interactive(*id))
                    && self.clip(*id).is_some_and(|r| r.contains(x, y))
            };
            self.hover = self.order.iter().rev().copied().find(over);
            self.hover = self.hover.filter(|&id| self.interactive(id));
        }
        pub fn tab(&mut self, reverse: bool) {
            self.focus = self.next_focus(reverse);
        }
        pub fn down(&mut self) {
            self.pressed = self.hover;
            self.focus = self.hover.filter(|id| !self.controls[id].row);
        }
        /// Rows sit directly after their group in the shared order.
        pub fn rows(&mut self, group: Id, rows: Vec<(Id, Control)>) {
            self.controls
                .retain(|_, c| !(c.row && c.parent == Some(group)));
            self.order.retain(|id| self.controls.contains_key(id));
            let at = 1 + self.order.iter().position(|&id| id == group).unwrap();
            self.order.splice(at..at, rows.iter().map(|r| r.0));
            self.controls.extend(rows);
        }
        /// Topmost painted control at a pixel center.
        pub fn painted(&self, x: f32, y: f32) -> Option<Id> {
            self.order.iter().rev().copied().find(|id| {
                let c = &self.controls[id];
                (!c.group || c.panel) && self.clip(*id).is_some_and(|r| r.contains(x, y))
            })
        }
    }
}

#[test]
fn order_matches_the_reference_model() {
    use reference::{Control, Model};
    const W: usize = 64;
    let v = Viewport::new(W as u32, W as u32, 1.).unwrap();
    let mut text = Text::default();
    let theme = Theme {
        radius: 0.,
        ..Theme::DARK
    };
    for seed in 1..=100 {
        let mut r = Rng::new(seed);
        let mut u = Ui::default();
        u.theme = theme;
        let mut m = Model::default();
        let mut color = 0x010203;
        let mut list = VirtualList::new(&mut u, 6., 1)
            .unwrap()
            .with_style(Style::Flat);
        let control = |group, panel, rect, color| Control {
            parent: None,
            group,
            panel,
            row: false,
            rect,
            enabled: true,
            color,
        };
        m.controls
            .insert(list.group(), control(true, false, Rect::default(), 0));
        m.order.push(list.group());
        for step in 0..100 {
            let mut int = |a: i32, b: i32| (a + r.below((b - a) as usize) as i32) as f32;
            let rect = Rect::new(int(-6, 56), int(-6, 56), int(0, 40), int(0, 40));
            let mut plain = m.order.clone();
            plain.retain(|id| !m.controls[id].row);
            let id = (!plain.is_empty()).then(|| r.pick(&plain));
            color = (color + 0x030507) & 0xffffff;
            match (r.below(20), id) {
                (0..=3, _) | (_, None) => {
                    let kind = r.below(4);
                    let id = match kind {
                        0 => u.group(rect),
                        1 => u.panel(rect, Paint(Ink::Rgb(color), 255), 0.),
                        _ => {
                            // One color for every state keeps pixels exact.
                            let id = u.button("", Style::Normal);
                            let tokens = Tokens {
                                foreground: Some(color),
                                surface: Some(color),
                                focus: Some(color),
                                ..Default::default()
                            };
                            u.set_tokens(id, tokens);
                            u.set_bounds(id, rect);
                            id
                        }
                    };
                    m.controls
                        .insert(id, control(kind < 2, kind == 1, rect, color));
                    m.order.push(id);
                }
                (4..=6, Some(id)) => {
                    let parent = (r.below(5) > 0).then(|| r.pick(&plain));
                    assert_eq!(u.set_parent(id, parent), m.set_parent(id, parent));
                }
                (7, Some(id)) => {
                    assert!(u.remove(id));
                    m.remove(id);
                }
                (8 | 9, Some(id)) => {
                    u.set_bounds(id, rect);
                    m.set_bounds(id, rect);
                }
                (10, Some(id)) => {
                    let on = r.flip();
                    u.set_enabled(id, on);
                    m.set_enabled(id, on);
                }
                (11, Some(id)) => {
                    let id = r.flip().then_some(id);
                    u.set_modal(id);
                    m.set_modal(id);
                }
                (12 | 13, _) => {
                    let reverse = r.flip();
                    u.input(Input::Tab { reverse });
                    m.tab(reverse);
                }
                (14, _) => {
                    if !u.input(Input::Down).outside {
                        m.down();
                    } else {
                        m.pressed = m.hover;
                    }
                }
                (15, _) => {
                    u.input(Input::Up);
                    m.pressed = None;
                }
                (16, Some(id)) => {
                    u.input(Input::Focus(id));
                    if m.interactive(id) {
                        m.focus = Some(id);
                    }
                }
                _ => {
                    // Moving rows drops their hover, so start without one.
                    u.input(Input::Leave);
                    m.hover = None;
                    if u.resolve(list.group().raw()).is_some() {
                        m.pressed = None;
                        u.input(Input::Up);
                        let at = f64::from(r.below(200) as u32);
                        list.show(&mut u, rect, 50, at, |_, _| {});
                        m.set_bounds(list.group(), u.bounds(list.group()).unwrap());
                        let rows = list.rows().map(|(i, id)| {
                            let c = Control {
                                parent: Some(list.group()),
                                row: true,
                                ..control(false, false, u.bounds(id).unwrap(), 0x400000 + i as u32)
                            };
                            (id, c)
                        });
                        let rows: Vec<_> = rows.collect();
                        for (id, c) in &rows {
                            let r = Rect::new(0., 0., c.rect.w, c.rect.h);
                            let paint = Paint(Ink::Rgb(c.color), 255);
                            u.set_pieces(*id, vec![Piece::fill(r, 0., paint)]);
                        }
                        m.rows(list.group(), rows);
                    }
                }
            }
            let at = format!("seed {seed}, step {step}");
            assert_eq!(u.focused(), m.focus, "focus, {at}");
            let (x, y) = (r.below(W) as f32 + 0.5, r.below(W) as f32 + 0.5);
            u.input(Input::Move(x, y));
            m.hit(x, y);
            assert_eq!(u.hovered(), m.hover, "hover, {at}");
            assert_eq!((u.pressed(), u.modal()), (m.pressed, m.modal), "{at}");

            let tree = u.semantics(v, "");
            let (_, nodes) = tree.nodes.split_last().unwrap();
            let ids: Vec<u64> = nodes.iter().map(|n| n.0.0).collect();
            let expected: Vec<u64> = m.order.iter().map(|id| id.raw()).collect();
            assert_eq!(ids, expected, "order, {at}");
            for (&id, (_, node)) in m.order.iter().zip(nodes) {
                let children = m.order.iter().filter(|c| m.controls[c].parent == Some(id));
                let children: Vec<u64> = children.map(|c| c.raw()).collect();
                let found: Vec<u64> = node.children().iter().map(|c| c.0).collect();
                assert_eq!(found, children, "children, {at}");
                let bounds = node
                    .bounds()
                    .map(|b| [b.x0 as f32, b.y0 as f32, b.x1 as f32, b.y1 as f32]);
                let clip = m.clip(id).map(|r| [r.x, r.y, r.x + r.w, r.y + r.h]);
                assert_eq!(bounds, clip, "clip, {at}");
                assert_eq!(node.is_hidden(), clip.is_none(), "{at}");
                assert_eq!(node.is_disabled(), !m.enabled(id), "{at}");
                assert_eq!(
                    node.supports_action(accesskit::Action::Click),
                    m.interactive(id),
                    "{at}"
                );
            }
            if step % 9 == 0 {
                let mut pixels = vec![0; W * W];
                u.scene(v, &mut text)
                    .paint(&mut pixels, v.bounds())
                    .unwrap();
                // Every seventh pixel still reaches all rows and columns.
                for (i, &pixel) in pixels.iter().enumerate().step_by(7) {
                    let top = m.painted((i % W) as f32 + 0.5, (i / W) as f32 + 0.5);
                    // Presses darken buttons and disabled rows fade.
                    if top.is_some_and(|id| {
                        m.pressed == Some(id) || m.controls[&id].row && !m.enabled(id)
                    }) {
                        continue;
                    }
                    let color = top.map_or(theme.background, |id| m.controls[&id].color);
                    assert_eq!(pixel, color, "pixel {},{}, {at}", i % W, i / W);
                }
            }
        }
    }
}
