//! Seeded random operations against the public API. A failure names its seed
//! and step, and the same seed always replays the same operations.
use accesskit::{Node, NodeId, TreeUpdate};
use accesskit_consumer::{NodeRef, TreeChangeHandler};
use nativyra_core::{Rect, Viewport};
use nativyra_layout::Track;
use nativyra_render::Text;
use nativyra_ui::*;
use std::collections::{BTreeSet, HashMap};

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

/// What a platform adapter knows after receiving only updates.
struct Listener {
    tree: accesskit_consumer::Tree,
    nodes: HashMap<NodeId, Node>,
    focus: NodeId,
}
struct Ignore;
impl TreeChangeHandler for Ignore {
    fn node_added(&mut self, _: &NodeRef) {}
    fn node_updated(&mut self, _: &NodeRef, _: &NodeRef) {}
    fn focus_moved(&mut self, _: Option<&NodeRef>, _: Option<&NodeRef>) {}
    fn node_removed(&mut self, _: &NodeRef) {}
}
impl Listener {
    fn new(first: TreeUpdate) -> Self {
        Self {
            tree: accesskit_consumer::Tree::new(first.clone(), true),
            focus: first.focus,
            nodes: first.nodes.into_iter().collect(),
        }
    }
    fn apply(&mut self, update: TreeUpdate) {
        // Panics for orphans, duplicates, missing children or missing focus.
        self.tree
            .update_and_process_changes(update.clone(), &mut Ignore);
        self.focus = update.focus;
        self.nodes.extend(update.nodes);
        let mut reachable = HashMap::new();
        let mut open = vec![NodeId(0)];
        while let Some(id) = open.pop() {
            let node = self.nodes.remove(&id).expect("listed child exists");
            open.extend(node.children());
            reachable.insert(id, node);
        }
        self.nodes = reachable;
    }
    fn assert_knows(&self, full: TreeUpdate, what: impl std::fmt::Display) {
        assert_eq!(self.focus, full.focus, "focus, {what}");
        assert_eq!(self.nodes.len(), full.nodes.len(), "{what}");
        for (id, node) in full.nodes {
            assert_eq!(self.nodes.get(&id), Some(&node), "{id:?}, {what}");
        }
    }
}

/// Paints only reported damage into a persistent buffer, like a host.
struct Host {
    ui: Ui,
    text: Text,
    pixels: Vec<u32>,
    v: Viewport,
    /// Alternates between both ways to read damage.
    rects: bool,
}
impl Host {
    fn new(text: Text, v: Viewport) -> Self {
        let pixels = vec![0; (v.size().0 * v.size().1) as usize];
        Self {
            ui: Ui::default(),
            text,
            pixels,
            v,
            rects: false,
        }
    }
    fn frame(&mut self, what: impl std::fmt::Display) {
        self.ui.layout(&mut self.text, self.v);
        assert!(!self.ui.layout(&mut self.text, self.v), "settled, {what}");
        let scene = self.ui.scene(self.v, &mut self.text);
        self.rects = !self.rects;
        let damage = if self.rects {
            self.ui.take_damage_rects(self.v)
        } else {
            self.ui.take_damage(self.v).into_iter().collect()
        };
        assert!(damage.len() <= 4);
        for region in damage {
            scene.paint(&mut self.pixels, region).unwrap();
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
fn incremental_painting_and_semantics_equal_full_ones() {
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
        let mut dialogs: Vec<Id> = Vec::new();
        let mut clock = std::time::Instant::now();
        h.frame("start");
        let mut listener = Listener::new(h.ui.semantics_update(h.v, "0").unwrap());
        h.ui.take_semantics_change();
        let (mut told, mut behind) = ((h.v, "0"), false);
        for step in 0..80 {
            let rect = Rect::new(
                r.range(-20., 170.),
                r.range(-20., 110.),
                r.range(0., 90.),
                r.range(0., 50.),
            );
            let ui = &mut h.ui;
            let id = (!ids.is_empty()).then(|| ids[r.below(ids.len())]);
            let op = match (r.below(43), id) {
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
                    let edit = match r.below(11) {
                        6 => Edit::Undo,
                        7 => Edit::Redo,
                        8 => Edit::BackspaceWord,
                        9 => Edit::Insert("two words\n"),
                        10 => Edit::WordLeft,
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
                    let mut items = vec![MenuItem::new("A").checked(true), MenuItem::separator()];
                    let more = [0, 9][r.below(2)];
                    items.extend((0..more).map(|i| MenuItem::new("B").enabled(i % 3 > 0)));
                    menu.open(ui, &items, (rect.x, rect.y), 80., window);
                    "menu open"
                }
                (17, _) => {
                    match r.below(4) {
                        0 | 1 => {
                            menu.close(ui);
                        }
                        2 => {
                            menu.scroll(ui, r.range(-90., 90.).into());
                        }
                        _ => {
                            menu.navigate(ui, r.pick(&[Step::Up, Step::Down, Step::PageDown]));
                        }
                    }
                    "menu"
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
                    if r.below(3) == 0 {
                        h.ui.set_text_scale(r.pick(&[1., 1.3, 2.]));
                    }
                    "resize"
                }
                (23, _) => {
                    let clicks = r.below(4) as u32;
                    ui.click_at(&mut h.text, h.v, r.range(0., 190.), clicks, r.flip());
                    "caret_at"
                }
                (24, Some(i)) => {
                    match r.below(6) {
                        4 => ui.set_masked(i, r.flip()),
                        5 => ui.set_read_only(i, r.flip()),
                        0 => ui.set_live(i, r.flip()),
                        1 => ui.set_kind(i, r.pick(&[Kind::Heading, Kind::Toggle(true)])),
                        2 => ui.set_placeholder(i, "Hint"),
                        _ => ui.set_name(i, r.pick(&["Name", "Other"])),
                    }
                    "describe"
                }
                (26 | 27, Some(i)) => {
                    let mut layout = match r.below(4) {
                        0 => Layout::row(3.),
                        1 => Layout::grid([GridTrack::Auto, GridTrack::Fraction(1.)], 2.),
                        2 => Layout::stack(),
                        _ => Layout::column(2.),
                    };
                    layout.scroll = r.flip();
                    layout.grow = r.pick(&[0., 1.]);
                    layout.padding = Edges::all(r.pick(&[0., 3.]));
                    if r.flip() {
                        (layout.width, layout.height) = (rect.w.into(), rect.h.into());
                    }
                    ui.set_layout(i, (r.below(5) > 0).then_some(layout));
                    "set_layout"
                }
                (28, Some(i)) => {
                    match r.below(5) {
                        0 => {
                            ui.set_hidden(i, r.flip());
                        }
                        1 => {
                            ui.scroll_to(i, r.range(0., 60.).into());
                        }
                        2 => {
                            ui.reveal(i);
                        }
                        3 => ui.set_direction(r.pick(&[
                            Direction::LeftToRight,
                            Direction::LeftToRight,
                            Direction::RightToLeft,
                        ])),
                        _ => {
                            ui.wheel(r.range(-50., 50.).into());
                        }
                    }
                    "scroll"
                }
                (30 | 31, _) => {
                    let some = r.flip().then_some(0);
                    let id = match r.below(10) {
                        0 => ui.checkbox("Check", r.pick(&[Check::On, Check::Mixed])),
                        1 => ui.switch("Switch", r.flip()),
                        2 => ui.radio_group(["A", "B", "C"], some),
                        3 => ui.tab_bar(["One", "Two"], 1),
                        4 => ui.slider(0. ..=9., 1., 4.).unwrap(),
                        5 => ui.number_field(-9. ..=9., 0.5, 4.).unwrap(),
                        6 => ui.combo_box(["Red", "Green", "Blue"], some),
                        7 => ui.progress(r.pick(&[None, Some(0.4)])),
                        8 => {
                            let target = id.unwrap();
                            let axis = r.pick(&[Axis::Horizontal, Axis::Vertical]);
                            ui.splitter(target, axis, 5. ..=80.).unwrap()
                        }
                        _ => {
                            let id = ui.tree_view(12.).unwrap();
                            let items = (0..30).map(|n| TreeItem::new(n, n as usize % 3, "Leaf"));
                            ui.set_items(id, items.collect());
                            id
                        }
                    };
                    ui.set_bounds(id, rect);
                    ids.push(id);
                    "widget"
                }
                (32 | 33, _) => {
                    let key = r.pick(&[
                        Press::Up,
                        Press::Down,
                        Press::Left,
                        Press::Right,
                        Press::Home,
                        Press::End,
                        Press::PageDown,
                        Press::Enter,
                        Press::Escape,
                        Press::Char('b'),
                    ]);
                    ui.key(key);
                    "key"
                }
                (34, Some(i)) => {
                    match r.below(5) {
                        0 => {
                            ui.set_check(i, r.pick(&[Check::Off, Check::On, Check::Mixed]));
                        }
                        1 => {
                            ui.set_value(i, r.range(-12., 80.).into());
                        }
                        2 => {
                            ui.set_progress(i, Some(r.range(0., 1.).into()));
                        }
                        3 => {
                            ui.set_open(i, r.below(30), r.flip());
                        }
                        _ => {
                            ui.select(i, r.pick(&[None, Some(0), Some(1), Some(20)]));
                        }
                    }
                    "change"
                }
                (35, Some(i)) => {
                    if r.below(3) == 0 {
                        ui.close_popups();
                    } else {
                        let sub = vec![MenuItem::new("X"), MenuItem::new("Y")];
                        let mut items = vec![MenuItem::new("A"), MenuItem::new("B").submenu(sub)];
                        let more = r.pick(&[0, 9]);
                        items.extend((0..more).map(|_| MenuItem::new("C")));
                        let at = r.flip().then_some((rect.x, rect.y));
                        ui.open_menu(i, at, 70., items);
                    }
                    "open_menu"
                }
                (36, _) => {
                    if dialogs.len() < 3 && r.flip() {
                        let id = ui.open_dialog("Dialog", Layout::column(4.));
                        ui.build(id, |b| {
                            b.checkbox("Sure", false);
                            b.button("OK").tooltip("Close");
                        });
                        dialogs.push(id);
                    } else if !dialogs.is_empty() {
                        let id = dialogs.remove(r.below(dialogs.len()));
                        assert!(ui.close_dialog(id));
                    }
                    "dialog"
                }
                (37, Some(i)) => {
                    if r.below(3) == 0 {
                        ui.bring_to_front(i);
                    } else if r.flip() {
                        ui.set_tooltip(i, r.pick(&["Tip", "A longer tip", ""]));
                    } else {
                        ui.set_caret_visible(r.flip());
                    }
                    "tooltip"
                }
                (38, Some(i)) => {
                    let paint = Paint(Ink::Accent, 200);
                    let blur = r.range(0., 9.);
                    let offset = (r.range(-9., 9.), r.range(-9., 9.));
                    let look = Look {
                        radius: r.flip().then_some(5.),
                        border: r.flip().then_some((2., Paint::TEXT)),
                        gradient: r.flip().then_some(Gradient {
                            from: paint,
                            to: Paint(Ink::Surface, 255),
                            vertical: r.flip(),
                        }),
                        shadow: (r.below(3) > 0).then_some(Shadow {
                            blur,
                            offset,
                            paint,
                        }),
                    };
                    ui.set_look(i, look);
                    "look"
                }
                (39, Some(i)) => {
                    let icon = Image::mask(4, 4, (0..16).map(|n| n * 16).collect(), [255; 4]);
                    let icon = Picture::from(icon.unwrap());
                    match r.below(4) {
                        0 => {
                            let id = ui.image(icon, r.pick(&["Picture", ""]));
                            ui.set_bounds(id, rect);
                            ids.push(id);
                        }
                        1 => {
                            ui.set_image_style(i, r.pick(&[Fit::Contain, Fit::Cover]), None);
                            ui.set_image(i, icon);
                        }
                        _ => {
                            ui.set_icon(i, r.flip().then_some(icon), 12.);
                        }
                    }
                    "image"
                }
                (40, Some(i)) => {
                    let paint = Paint::ACCENT;
                    let pieces = vec![
                        Piece::border(rect, 3., 1.5, paint),
                        Piece::line((0., 0.), (rect.w, rect.h), 2., paint),
                        Piece::polygon([(0., 9.), (20., 0.), (9., 30.)], Paint::TEXT),
                        Piece::Shadow {
                            rect,
                            radius: 2.,
                            blur: 6.,
                            paint,
                        },
                    ];
                    let some = r.below(5);
                    ui.set_pieces(i, pieces.into_iter().take(some).collect());
                    "pieces"
                }
                (41, _) => {
                    let text = r.pick(&["One\ntwo\n\nthree", "A text that wraps and wraps"]);
                    let spans = vec![Span {
                        bold: true,
                        paint: Some(Paint::ACCENT),
                        ..Span::new(2..9)
                    }];
                    let id = if r.flip() {
                        ui.text_area(text).unwrap()
                    } else {
                        ui.rich_text(text, spans.clone()).unwrap()
                    };
                    ui.set_bounds(id, rect);
                    ui.input(Input::Focus(id));
                    if r.flip() {
                        ui.set_spans(id, spans);
                    }
                    ids.push(id);
                    "text_area"
                }
                (42, _) => {
                    for _ in 0..r.below(4) {
                        let edit = match r.below(9) {
                            0 => Edit::Up,
                            1 => Edit::Down,
                            2 => Edit::PageUp,
                            3 => Edit::PageDown,
                            4 => Edit::Home,
                            5 => Edit::End,
                            6 => Edit::TextStart,
                            7 => Edit::TextEnd,
                            _ => Edit::Insert("more\nlines "),
                        };
                        ui.edit(edit, r.flip());
                    }
                    "edit lines"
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
            // Time passes in steps around the delays of menus and tooltips.
            clock += std::time::Duration::from_millis(r.below(500) as u64);
            h.ui.tick(clock);
            if r.flip() {
                while h.ui.next_event().is_some() {}
            }
            let what = format!("{op}, seed {seed}, step {step}");
            h.frame(&what);
            // Hosts may skip frames, so changes also have to add up.
            behind |= h.ui.take_semantics_change();
            if r.below(3) > 0 {
                let title = r.pick(&["0", "0", "0", "1"]);
                if let Some(update) = h.ui.semantics_update(h.v, title) {
                    listener.apply(update);
                }
                listener.assert_knows(h.ui.semantics(h.v, title), &what);
                (told, behind) = ((h.v, title), false);
            } else if !behind {
                listener.assert_knows(h.ui.semantics(told.0, told.1), &what);
            }
        }
        text = h.text;
    }
}

/// The original storage: one creation-ordered vector and plain linear scans.
/// Paint, hit and tab order are defined by it.
mod reference {
    use super::*;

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
        pub fn bring_to_front(&mut self, id: Id) {
            let inside = |c: &Id| self.path(*c).any(|p| p == id);
            let (moved, mut order): (Vec<Id>, Vec<Id>) =
                self.order.iter().partition(|&c| inside(c));
            order.extend(moved);
            self.order = order;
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
            match (r.below(21), id) {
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
                // Lists would take their rows along.
                (20, Some(id)) if id != list.group() => {
                    u.bring_to_front(id);
                    m.bring_to_front(id);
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
                    // A ring in the color of its button is set off by a gap.
                    if top.is_some() && top == m.focus && pixel == theme.background {
                        continue;
                    }
                    assert_eq!(pixel, color, "pixel {},{}, {at}", i % W, i / W);
                }
            }
        }
    }
}

/// The selection as plain lists, with the rules of the documentation.
#[derive(Default)]
struct Model {
    rows: Vec<u64>,
    selected: BTreeSet<u64>,
    current: Option<u64>,
    anchor: Option<u64>,
}
impl Model {
    fn index(&self, key: Option<u64>) -> Option<usize> {
        self.rows.iter().position(|&k| Some(k) == key)
    }
    fn go(&mut self, row: usize, m: Modifiers, keep: bool) {
        let key = self.rows[row];
        self.current = Some(key);
        if !m.shift && !m.command {
            (self.selected, self.anchor) = ([key].into(), Some(key));
        } else if !m.shift {
            self.anchor = Some(key);
            if !keep && !self.selected.remove(&key) {
                self.selected.insert(key);
            }
        } else {
            let from = self.index(self.anchor).unwrap_or(row);
            self.anchor = Some(self.rows[from]);
            let range = self.rows[from.min(row)..=from.max(row)].iter().copied();
            if !m.command {
                self.selected.clear();
            }
            self.selected.extend(range);
        }
    }
    fn set_rows(&mut self, rows: Vec<u64>) {
        self.rows = rows;
        self.current = self.current.filter(|k| self.rows.contains(k));
        self.anchor = self.anchor.filter(|k| self.rows.contains(k));
    }
}

fn random_table(seed: u64, text: Text) -> Text {
    let mut rng = Rng::new(seed);
    let v = Viewport::new(320, 200, rng.pick(&[1., 1.25, 1.5, 2.])).unwrap();
    let mut h = Host::new(text, v);
    if rng.below(3) == 0 {
        h.ui.set_direction(Direction::RightToLeft);
    }
    let mut table = Table::new(&mut h.ui, None, 18.).unwrap();
    table.set_mode(&mut h.ui, SelectionMode::Multiple);
    let (mut w, mut hh) = (v.bounds().w, v.bounds().h);
    table.layout(&mut h.ui, Rect::new(0., 0., w, hh));
    let (mut model, mut next, mut stamp) = (Model::default(), 0u64, 0u64);
    let fill = |stamp: u64| {
        move |row: Row, column: usize, cell: &mut Cell| {
            let area = cell.area();
            if (row.key + column as u64).is_multiple_of(3) {
                let wide = Rect::new(area.x - 9., 2., area.w + 40., 12.);
                cell.piece(Piece::fill(wide, 3., Paint::ACCENT));
            }
            cell.text(format!("{}.{column}/{}", row.key, stamp));
        }
    };
    let mut listener = None;
    for step in 0..120 {
        let what = rng.below(16);
        let m = Modifiers {
            shift: rng.flip(),
            command: rng.flip(),
            alt: false,
        };
        let shown = table.visible();
        match what {
            0 => {
                let columns = (0..rng.below(9)).map(|i| {
                    let least = rng.range(0., 90.);
                    let grow = rng.pick(&[0., 0., 1.]);
                    let track = Track::new(least, f32::INFINITY, grow).unwrap();
                    let mut c = Column::new(format!("C{i}"), track);
                    if rng.flip() {
                        c = c.resizable(10. ..=200.);
                    }
                    if rng.below(4) == 0 {
                        c = c.pinned();
                    }
                    if rng.below(4) == 0 {
                        c = c.editable();
                    }
                    c
                });
                let columns: Vec<_> = columns.collect();
                table.set_columns(&mut h.ui, columns);
                table.layout(&mut h.ui, Rect::new(0., 0., w, hh));
            }
            1 | 2 => {
                // Insert, delete and shuffle.
                let mut rows = model.rows.clone();
                for _ in 0..rng.below(30) {
                    rows.insert(rng.below(rows.len() + 1), next);
                    next += 1;
                }
                rows.retain(|_| rng.below(8) > 0);
                if rng.flip() {
                    for i in (1..rows.len()).rev() {
                        rows.swap(i, rng.below(i + 1));
                    }
                }
                model.set_rows(rows.clone());
                table.set_rows(rows);
                if rng.flip() {
                    table.prune();
                    let rows = &model.rows;
                    model.selected.retain(|k| rows.contains(k));
                }
            }
            3 => {
                table.scroll(rng.range(-300., 300.).into());
            }
            4 => {
                table.scroll_sideways(&mut h.ui, rng.range(-200., 200.).into());
            }
            5 => {
                (w, hh) = (rng.range(0., 320.), rng.range(0., 200.));
                table.layout(&mut h.ui, Rect::new(0., 0., w, hh));
            }
            6 => {
                let column = rng.below(9);
                let width = rng.flip().then(|| rng.range(0., 250.));
                table.set_width(&mut h.ui, column, width);
            }
            7 if !model.rows.is_empty() => {
                let key = rng.pick(&model.rows);
                let height = rng.flip().then(|| rng.range(4., 80.));
                table.set_height(key, height);
            }
            8..=10 if !shown.is_empty() => {
                let row = shown.start + rng.below(shown.len());
                let id =
                    h.ui.children(table.body())
                        .find(|&id| table.event(id) == Some(TableEvent::Row(row)));
                if let Some(id) = id {
                    h.ui.set_modifiers(m);
                    let r = h.ui.input(Input::Click(id));
                    if r.activated.is_some() {
                        table.control(&mut h.ui, &Event::Activated(id));
                        model.go(row, m, false);
                    }
                }
            }
            11 | 12 => {
                table.cancel_edit(&mut h.ui);
                h.ui.input(Input::Focus(table.body()));
                let last = model.rows.len().checked_sub(1);
                let at = model.index(model.current);
                let to = last.map(|last| match rng.below(4) {
                    0 => (Press::Down, at.map_or(0, |i| (i + 1).min(last))),
                    1 => (Press::Up, at.map_or(last, |i| i.saturating_sub(1))),
                    2 => (Press::Home, 0),
                    _ => (Press::End, last),
                });
                let m = Modifiers { command: true, ..m };
                if let Some((key, row)) = to
                    && table.key(&mut h.ui, key, m)
                {
                    model.go(row, m, true);
                }
            }
            13 if !model.rows.is_empty() && !table.columns().is_empty() => {
                let column = rng.below(table.columns().len());
                let key = rng.pick(&model.rows);
                assert!(table.edit(&mut h.ui, key, column, "edit"));
                // Going there makes the row current.
                model.current = Some(key);
            }
            14 => {
                stamp += 1;
                table.refresh();
            }
            _ => {
                h.ui.input(Input::Move(rng.range(0., 320.), rng.range(0., 200.)));
            }
        }
        while h.ui.next_event().is_some() {}
        while table.next_change().is_some() {}
        let at = format!("table {seed}, step {step}, operation {what}");
        table.show(&mut h.ui, fill(stamp));
        h.frame(&at);
        assert!(
            table.selected_keys().eq(model.selected.iter().copied()),
            "{at}"
        );
        assert_eq!(table.current().map(|r| r.key), model.current, "{at}");
        let update = h.ui.semantics_update(h.v, "");
        let listener = match (&mut listener, update) {
            (None, Some(first)) => listener.insert(Listener::new(first)),
            (Some(l), Some(update)) => {
                l.apply(update);
                l
            }
            (Some(l), None) => l,
            (None, None) => unreachable!("the first update is complete"),
        };
        if step % 8 == 0 {
            // Filling everything again must not make a difference.
            let before = h.pixels.clone();
            table.refresh();
            table.show(&mut h.ui, fill(stamp));
            h.frame(&at);
            assert!(before == h.pixels, "an outdated row, {at}");
            if let Some(update) = h.ui.semantics_update(h.v, "") {
                listener.apply(update);
            }
            listener.assert_knows(h.ui.semantics(h.v, ""), &at);
        }
    }
    h.text
}
#[test]
fn random_tables_stay_consistent() {
    let mut text = Text::default();
    for seed in 0..60 {
        text = random_table(seed, text);
    }
}
