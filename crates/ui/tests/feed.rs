//! Rows of different heights: what exists, and what stays in place.
use nativyra_ui::*;
use std::collections::HashMap;

struct App {
    ui: Ui,
    text: Text,
    v: Viewport,
    feed: Feed,
    /// Heights that the content of rows really has.
    heights: HashMap<u64, f32>,
    filled: usize,
}
impl App {
    fn new(rows: u64, follow: bool) -> Self {
        let mut ui = Ui::default();
        let mut feed = Feed::new(&mut ui, None, Layout::column(10.)).unwrap();
        feed.set_follow(&mut ui, follow);
        assert!(feed.set_rows(&mut ui, 0..rows));
        let mut app = Self {
            ui,
            text: Text::default(),
            v: Viewport::new(300, 200, 1.).unwrap(),
            feed,
            heights: HashMap::new(),
            filled: 0,
        };
        app.settle();
        app
    }
    fn height(&self, key: u64) -> f32 {
        let usual = 20. + (key * 37 % 90) as f32;
        self.heights.get(&key).copied().unwrap_or(usual)
    }
    fn update(&mut self) {
        let (heights, filled) = (&self.heights, &mut self.filled);
        self.feed.update(&mut self.ui, |ui, row, key| {
            *filled += 1;
            let usual = 20. + (key * 37 % 90) as f32;
            let height = heights.get(&key).copied().unwrap_or(usual);
            let inner = ui.button(format!("{key}"), Style::Normal);
            ui.set_parent(inner, Some(row));
            ui.adjust(inner, |l| l.height = height.into());
        });
    }
    /// What the desktop host does for one frame.
    fn settle(&mut self) {
        for round in 0.. {
            self.ui.layout(&mut self.text, self.v);
            let mut more = false;
            while let Some(event) = self.ui.next_event() {
                more |= event == Event::Scrolled(self.feed.area());
            }
            if !more {
                return;
            }
            assert!(round < 5, "does not come to rest");
            self.update();
        }
    }
    fn resize(&mut self, key: u64, height: f32) {
        self.heights.insert(key, height);
        if let Some(row) = self.feed.row(key) {
            let inner = self.ui.children(row).next().unwrap();
            self.ui.adjust(inner, |l| l.height = height.into());
        }
    }
    fn wheel(&mut self, by: f64) {
        let offset = self.offset();
        self.ui.scroll_to(self.feed.area(), offset + by);
        self.settle();
    }
    fn offset(&self) -> f64 {
        self.ui.scroll_offset(self.feed.area()).unwrap()
    }
    fn top(&self, key: u64) -> f32 {
        self.ui.bounds(self.feed.row(key).unwrap()).unwrap().y
    }
    /// The visible part is full, in order and without overlap.
    fn check(&self) {
        let rows: Vec<_> = self.feed.rows().collect();
        let mut seen: Option<(u64, Rect)> = None;
        for &(key, id) in &rows {
            let r = self.ui.bounds(id).unwrap();
            assert_eq!(r.h, self.height(key), "row {key}");
            if r.y < 200. && r.y + r.h > 0. {
                match seen {
                    Some((last, p)) => {
                        assert_eq!((key, r.y), (last + 1, p.y + p.h + 10.));
                    }
                    None => assert!(r.y <= 10. || key == 0, "gap above row {key}"),
                }
                seen = Some((key, r));
            }
        }
        let (_, last) = seen.expect("something is visible");
        assert!(last.y + last.h + 10. >= 200., "gap at the end");
        assert!(rows.len() < 40, "{} rows exist", rows.len());
    }
}

#[test]
fn only_near_rows_exist_and_scrolling_is_continuous() {
    let mut app = App::new(5000, false);
    app.check();
    assert_eq!((app.offset(), app.top(0)), (0., 0.));
    assert!(app.feed.row(40).is_none());
    // Heights become known on the way, which must not show as a jump.
    for step in [37.0f64, 120., 3., -60., 190., -15.] {
        for _ in 0..25 {
            let visible = |r: &(u64, Id), app: &App| {
                let b = app.ui.bounds(r.1).unwrap();
                b.y + b.h > step.max(0.) as f32
            };
            let (key, _) = app.feed.rows().find(|r| visible(r, &app)).unwrap();
            let (old, at) = (app.top(key), app.offset());
            app.wheel(step);
            app.check();
            if at + step >= 0. {
                assert_eq!(app.top(key), old - step as f32);
            }
        }
    }
    // A long way at once, and back up through rows nobody has seen.
    app.wheel(150_000.);
    app.check();
    let (first, _) = app.feed.rows().next().unwrap();
    assert!(first > 500);
    for _ in 0..60 {
        let (key, id) = app.feed.rows().find(|r| app.top(r.0) >= 0.).unwrap();
        let old = app.ui.bounds(id).unwrap().y;
        app.wheel(-130.);
        app.check();
        if let Some(row) = app.feed.row(key) {
            assert_eq!(app.ui.bounds(row).unwrap().y, old + 130.);
        }
    }
    let filled = app.filled;
    app.wheel(0.);
    assert_eq!(app.filled, filled, "nothing is filled twice");
}

#[test]
fn the_end_stays_in_view_until_the_user_leaves_it() {
    let mut app = App::new(300, true);
    let bottom = |app: &App, key| app.top(key) + app.height(key);
    assert_eq!(bottom(&app, 299), 200.);
    app.check();
    // The last answer grows, and another one comes.
    for height in [150., 180., 420.] {
        app.resize(299, height);
        app.settle();
        assert_eq!(bottom(&app, 299), 200.);
    }
    assert!(app.feed.set_rows(&mut app.ui, 0..301));
    app.update();
    app.settle();
    assert_eq!(bottom(&app, 300), 200.);
    let ui = &mut app.ui;
    assert!(app.feed.at_end(ui));
    // Reading further up, nothing moves.
    app.wheel(-100.);
    let top = app.top(299);
    app.resize(300, 500.);
    app.settle();
    assert_eq!(app.top(299), top);
    assert!(!app.feed.at_end(&mut app.ui));
    app.feed.scroll_to_end(&mut app.ui);
    app.settle();
    assert_eq!(bottom(&app, 300), 200.);
}

#[test]
fn rows_above_change_without_moving_what_is_read() {
    let mut app = App::new(400, false);
    assert!(app.feed.scroll_to(&mut app.ui, 200));
    app.settle();
    app.check();
    assert_eq!(app.top(200), 0.);
    app.wheel(5.);
    let above = app.feed.rows().next().unwrap().0;
    assert!(above < 200);
    app.resize(above, 300.);
    app.settle();
    assert_eq!(app.top(200), -5.);
    // Older messages were loaded, and one was deleted.
    let keys: Vec<u64> = (1000..1050).chain(0..150).chain(151..400).collect();
    assert!(app.feed.set_rows(&mut app.ui, keys));
    app.update();
    app.settle();
    assert_eq!(app.top(200), -5.);
    assert!(!app.feed.set_rows(&mut app.ui, [1, 2, 1]));
    assert!(!app.feed.scroll_to(&mut app.ui, 150));
    // The last row cannot be at the top.
    assert!(app.feed.scroll_to(&mut app.ui, 399));
    app.settle();
    assert_eq!(app.top(399) + app.height(399), 200.);
}

#[test]
fn focus_survives_scrolling_and_follows_the_order_on_screen() {
    let mut app = App::new(100, false);
    let after = app.ui.button("After", Style::Normal);
    app.ui.set_bounds(after, Rect::new(0., 0., 50., 20.));
    let inner = |app: &App, key| {
        let row = app.feed.row(key).unwrap();
        app.ui.children(row).next().unwrap()
    };
    let second = inner(&app, 1);
    app.ui.input(Input::Focus(second));
    app.wheel(3000.);
    assert_eq!(app.ui.focused(), Some(second));
    assert!(app.feed.row(3).is_none());
    assert_eq!(app.feed.key_of(&app.ui, second), Some(1));
    // Rows that came later are still before a control made earlier.
    app.ui.input(Input::Focus(after));
    app.update();
    app.settle();
    assert!(app.feed.row(1).is_none());
    app.ui.input(Input::Tab { reverse: true });
    let last = app.feed.rows().last().unwrap().0;
    assert_eq!(app.ui.focused(), Some(inner(&app, last)));
    for key in (last - 4..last).rev() {
        app.ui.input(Input::Tab { reverse: true });
        assert_eq!(app.ui.focused(), Some(inner(&app, key)));
    }
    // Something placed above the rows is hit and painted above them.
    let hit = |ui: &mut Ui| {
        ui.input(Input::Move(10., 10.));
        ui.hovered()
    };
    assert_eq!(hit(&mut app.ui), Some(after));
}

#[test]
fn keys_scroll_and_assistive_technology_knows_the_place() {
    let mut app = App::new(100, false);
    let v = app.v;
    assert!(app.feed.key(&mut app.ui, Press::PageDown));
    app.settle();
    assert_eq!(app.offset(), 180.);
    assert!(app.feed.key(&mut app.ui, Press::End));
    app.settle();
    app.check();
    assert!(app.feed.row(99).is_some() && !app.feed.key(&mut app.ui, Press::Up));
    let tree = app.ui.semantics(v, "");
    let node = |id: Id| &tree.nodes.iter().find(|n| n.0.0 == id.raw()).unwrap().1;
    let (area, row) = (app.feed.area(), app.feed.row(99).unwrap());
    assert_eq!(node(area).role(), accesskit::Role::List);
    assert_eq!(node(area).size_of_set(), Some(100));
    assert_eq!(node(row).role(), accesskit::Role::ListItem);
    assert_eq!(node(row).position_in_set(), Some(99));
    assert!(app.feed.key(&mut app.ui, Press::Home));
    app.settle();
    assert_eq!(app.top(0), 0.);
    app.feed.set_rows(&mut app.ui, []);
    app.update();
    app.settle();
    assert_eq!(app.feed.rows().count(), 0);
    let area = app.feed.area();
    app.ui.remove(area);
    app.update();
    assert!(!app.feed.key(&mut app.ui, Press::Home));
}
