//! Controls with a value: pointer, keyboard, events and what assistive
//! technology gets and can do.
use accesskit::{Action, ActionData, NodeId, Role, Toggled};
use accesskit_consumer::NodeRef;
use nativyra_ui::*;
use std::time::{Duration, Instant};

struct App {
    ui: Ui,
    text: Text,
    v: Viewport,
    page: Id,
}
impl App {
    fn new() -> Self {
        let mut ui = Ui::default();
        let page = ui.group(Rect::default());
        ui.build(page, |_| {});
        let v = Viewport::new(400, 300, 1.).unwrap();
        let text = Text::default();
        Self { ui, text, v, page }
    }
    fn layout(&mut self) {
        self.ui.layout(&mut self.text, self.v);
        self.ui.scene(self.v, &mut self.text);
    }
    fn build<R>(&mut self, content: impl FnOnce(&mut Builder) -> R) -> R {
        let made = self.ui.build(self.page, content);
        self.layout();
        made
    }
    fn events(&mut self) -> Vec<Event> {
        std::iter::from_fn(|| self.ui.next_event()).collect()
    }
    fn center(&self, id: Id) -> (f32, f32) {
        let r = self.ui.bounds(id).unwrap();
        (r.x + r.w * 0.5, r.y + r.h * 0.5)
    }
    fn click_at(&mut self, x: f32, y: f32) -> Response {
        self.ui.input(Input::Move(x, y));
        self.ui.input(Input::Down);
        self.ui.input(Input::Up)
    }
    fn click(&mut self, id: Id) -> Response {
        let (x, y) = self.center(id);
        self.click_at(x, y)
    }
    fn keys(&mut self, keys: impl IntoIterator<Item = Press>) {
        for key in keys {
            assert!(self.ui.key(key).is_some(), "{key:?} is used");
            self.layout();
        }
    }
    /// Look at a control like a platform adapter.
    fn see<R>(&self, id: Id, look: impl FnOnce(NodeRef) -> R) -> R {
        let tree = accesskit_consumer::Tree::new(self.ui.semantics(self.v, "App"), true);
        let found = nodes(tree.state().root());
        let id = NodeId(id.raw());
        look(*found.iter().find(|n| n.locate().0 == id).unwrap())
    }
    fn ask(&mut self, id: Id, action: Action, data: Option<ActionData>) -> Access {
        self.ui.perform(action, NodeId(id.raw()), data)
    }
}
fn nodes(root: NodeRef) -> Vec<NodeRef> {
    let mut all = vec![root];
    let mut i = 0;
    while i < all.len() {
        let node = all[i];
        all.extend(node.children());
        i += 1;
    }
    all
}

#[test]
fn check_boxes_and_switches() {
    let mut a = App::new();
    let (mail, wifi) = a.build(|b| {
        let mail = b.checkbox("Mail", Check::Mixed).id();
        (mail, b.switch("Wi-Fi", false).id())
    });
    a.see(mail, |n| {
        assert_eq!(
            (n.role(), n.toggled()),
            (Role::CheckBox, Some(Toggled::Mixed))
        );
        assert_eq!(n.label().as_deref(), Some("Mail"));
    });
    // The widget handles its activation itself.
    assert_eq!(a.click(mail).activated, None);
    a.ui.input(Input::Tab { reverse: false });
    assert_eq!(a.ui.focused(), Some(wifi));
    a.ui.input(Input::Activate);
    a.ask(mail, Action::Click, None);
    let on = |id, on| Event::Toggled {
        id,
        state: Check::from(on),
    };
    assert_eq!(
        a.events(),
        [on(mail, true), on(wifi, true), on(mail, false)]
    );
    a.see(wifi, |n| {
        assert_eq!((n.role(), n.toggled()), (Role::Switch, Some(Toggled::True)));
    });
    // Changes by the application are no events.
    assert!(a.ui.set_check(mail, Check::Mixed) && !a.ui.set_check(mail, Check::Mixed));
    assert!(!a.ui.set_check(wifi, true) && a.ui.set_check(wifi, Check::Mixed));
    assert_eq!(a.ui.check(wifi), Some(Check::Off));
    a.ui.set_enabled(mail, false);
    a.click(mail);
    assert_eq!((a.events(), a.ui.check(mail)), (vec![], Some(Check::Mixed)));
}

#[test]
fn one_tab_stop_and_arrows_for_choices() {
    let mut a = App::new();
    let (first, size, tabs) = a.build(|b| {
        let first = b.button("First").id();
        let size = b.radio_group("Size", ["S", "M", "L"], None).id();
        (first, size, b.tab_bar(["One", "Two", "Three"], 1).id())
    });
    let items: Vec<Id> = a.ui.children(size).collect();
    let titles: Vec<Id> = a.ui.children(tabs).collect();
    a.ui.set_enabled(items[1], false);
    a.ui.set_enabled(items[0], false);
    a.ui.input(Input::Focus(first));
    a.ui.input(Input::Tab { reverse: false });
    assert_eq!(a.ui.focused(), Some(items[2]), "the first that can be used");
    a.ui.set_enabled(items[0], true);
    a.ui.input(Input::Focus(first));
    a.ui.input(Input::Tab { reverse: false });
    assert_eq!(a.ui.focused(), Some(items[0]));
    a.keys([Press::Down]);
    assert_eq!(a.ui.focused(), Some(items[2]), "skips the disabled one");
    a.keys([Press::Down, Press::Up, Press::Home]);
    let picked = |id, index| Event::Selected { id, index };
    let expected = [2, 0, 2, 0].map(|i| picked(size, i));
    assert_eq!(a.events(), expected);
    a.ui.input(Input::Tab { reverse: false });
    assert_eq!(a.ui.focused(), Some(titles[1]));
    assert!(a.ui.key(Press::Down).is_none(), "not along a tab bar");
    a.keys([Press::Right, Press::Right, Press::End]);
    let expected = [2, 0, 2].map(|i| picked(tabs, i));
    assert_eq!(a.events(), expected);
    a.ui.set_direction(Direction::RightToLeft);
    a.layout();
    a.keys([Press::Right]);
    assert_eq!(a.ui.selected(tabs), Some(1));
    a.events();
    a.click(titles[0]);
    a.click(titles[0]);
    assert_eq!(a.events(), [picked(tabs, 0)]);

    a.see(items[0], |n| {
        assert_eq!(
            (n.role(), n.toggled()),
            (Role::RadioButton, Some(Toggled::True))
        );
    });
    a.see(size, |n| {
        assert_eq!(
            (n.role(), n.label().as_deref()),
            (Role::RadioGroup, Some("Size"))
        );
    });
    a.see(titles[0], |n| {
        assert_eq!((n.role(), n.is_selected()), (Role::Tab, Some(true)));
    });
    a.see(tabs, |n| assert_eq!(n.role(), Role::TabList));
}

#[test]
fn slider_by_pointer_keyboard_and_request() {
    let mut a = App::new();
    let id = a.build(|b| b.slider("Volume", 0. ..=100., 5., 50.).id());
    let r = a.ui.bounds(id).unwrap();
    a.ui.input(Input::Move(r.x + 1., r.y + 5.));
    a.ui.input(Input::Down);
    // Outside the control the pointer still drags.
    a.ui.input(Input::Move(r.x + r.w * 0.5, 299.));
    a.ui.input(Input::Up);
    a.ui.input(Input::Move(r.x, 299.));
    // Movements in between are only reported with their last value.
    assert_eq!(a.events(), [Event::Changed { id, value: 50. }]);
    a.keys([Press::Right, Press::Up]);
    assert_eq!(a.ui.value(id), Some(60.));
    a.keys([Press::PageDown]);
    assert_eq!(a.ui.value(id), Some(10.));
    a.keys([Press::Left, Press::PageDown, Press::Left]);
    assert_eq!(a.ui.value(id), Some(0.));
    a.keys([Press::End]);
    a.ui.set_direction(Direction::RightToLeft);
    a.layout();
    a.keys([Press::Right]);
    assert_eq!(a.ui.value(id), Some(95.));
    a.see(id, |n| {
        assert_eq!((n.role(), n.numeric_value()), (Role::Slider, Some(95.)));
        assert_eq!(n.min_numeric_value(), Some(0.));
        assert_eq!(n.max_numeric_value(), Some(100.));
        assert_eq!(n.numeric_value_step(), Some(5.));
    });
    a.events();
    assert!(a.ask(id, Action::Decrement, None).response.changed);
    a.ask(id, Action::SetValue, Some(ActionData::NumericValue(33.)));
    assert_eq!(a.events(), [Event::Changed { id, value: 35. }]);
    a.ask(
        id,
        Action::SetValue,
        Some(ActionData::NumericValue(f64::NAN)),
    );
    assert!(!a.ui.set_value(id, f64::INFINITY));
    assert_eq!(a.ui.value(id), Some(35.));
    for (range, step) in [(1. ..=1., 1.), (0. ..=f64::MAX, -1.), (f64::NAN..=2., 0.)] {
        assert_eq!(a.ui.slider(range, step, 0.), None);
    }
    let free = a.ui.slider(-1. ..=1., 0., 0.123).unwrap();
    assert_eq!(a.ui.value(free), Some(0.123));
}

#[test]
fn number_field_parses_when_left() {
    let mut a = App::new();
    let (id, other) = a.build(|b| {
        let id = b.number_field("Price", -5. ..=10., 0.25, 1.).id();
        (id, b.button("Other").id())
    });
    assert_eq!(a.ui.text(id), Some("1.00"));
    a.ui.input(Input::Focus(id));
    let write = |a: &mut App, text: &str| {
        a.ui.edit(Edit::SelectAll, false);
        a.ui.edit(Edit::Insert(text), false);
    };
    write(&mut a, " 2.337");
    assert_eq!((a.ui.value(id), a.events()), (Some(1.), vec![]));
    a.keys([Press::Enter]);
    assert_eq!((a.ui.text(id), a.ui.value(id)), (Some("2.34"), Some(2.34)));
    // In a form Enter may then mean the default button.
    assert!(a.ui.key(Press::Enter).is_none());
    write(&mut a, "99");
    a.keys([Press::Down]);
    assert_eq!(a.ui.text(id), Some("9.75"));
    write(&mut a, "nonsense");
    a.click(other);
    assert_eq!(a.ui.text(id), Some("9.75"));
    a.events();
    // Buttons at the end change the value without moving the caret there.
    let r = a.ui.bounds(id).unwrap();
    a.click_at(r.x + r.w - 5., r.y + 3.);
    assert_eq!(a.events(), [Event::Changed { id, value: 10. }]);
    a.click_at(r.x + r.w - 5., r.y + r.h - 3.);
    assert_eq!(a.ui.text(id), Some("9.75"));
    a.see(id, |n| {
        assert_eq!(
            (n.role(), n.numeric_value()),
            (Role::SpinButton, Some(9.75))
        );
        assert_eq!(n.label().as_deref(), Some("Price"));
    });
    let value = ActionData::Value("-7".into());
    a.ask(id, Action::SetValue, Some(value));
    assert_eq!(a.ui.value(id), Some(-5.));

    let mut strings = Strings::default();
    strings.decimal = ',';
    a.ui.set_strings(strings);
    assert_eq!(a.ui.text(id), Some("-5,00"));
    a.ui.input(Input::Focus(id));
    for (typed, value) in [("1,5", 1.5), ("2.5", 2.5)] {
        write(&mut a, typed);
        a.keys([Press::Enter]);
        assert_eq!(a.ui.value(id), Some(value));
    }
    a.ui.set_read_only(id, true);
    a.events();
    assert!(a.ui.key(Press::Up).is_none());
    a.click_at(r.x + r.w - 5., r.y + 3.);
    a.ask(id, Action::Increment, None);
    assert_eq!((a.ui.value(id), a.events()), (Some(2.5), vec![]));
}

#[test]
fn combo_box_opens_scrolls_and_searches() {
    let mut a = App::new();
    let names: Vec<String> = (0..40).map(|i| format!("Item {i}")).collect();
    let (id, below) = a.build(|b| {
        let mut names = names.clone();
        names[7] = "Zebra".into();
        let id = b.combo_box("Thing", names, Some(3));
        let id = id.layout(|l| l.align_self = Some(Place::Start)).id();
        (id, b.button("Below").id())
    });
    a.ui.input(Input::Focus(id));
    // Closed: arrows and letters change the value at once.
    a.keys([Press::Down, Press::Char('z')]);
    assert_eq!(a.ui.text(id), Some("Zebra"));
    let picked = |index| Event::Selected { id, index };
    assert_eq!(a.events(), [picked(4), picked(7)]);
    a.ui.input(Input::Activate);
    assert!(a.ui.is_expanded(id));
    a.layout();
    let option = a.ui.focused().unwrap();
    a.see(option, |n| {
        assert_eq!(
            (n.role(), n.is_selected()),
            (Role::ListBoxOption, Some(true))
        );
        assert_eq!(n.label().as_deref(), Some("Zebra"));
    });
    a.keys([Press::End, Press::Up]);
    let last = a.ui.focused().unwrap();
    let r = a.ui.bounds(last).unwrap();
    assert!(r.y >= 0. && r.y + r.h <= 300., "scrolled into the window");
    a.keys([Press::Escape]);
    assert_eq!((a.ui.focused(), a.ui.is_expanded(id)), (Some(id), false));
    assert!(a.events().is_empty());

    // The press that closes the list does nothing else.
    a.ask(id, Action::Expand, None);
    assert!(a.ui.is_expanded(id));
    a.ui.input(Input::Move(399., 299.));
    let r = a.ui.input(Input::Down);
    assert!(!r.outside && r.changed && !a.ui.is_expanded(id));
    a.ui.input(Input::Up);
    a.click(id);
    a.layout();
    let shown = a.ui.focused().unwrap();
    let (x, y) = a.center(shown);
    a.ui.input(Input::Move(x, y));
    assert!(a.ui.wheel(24.), "the list scrolls under the pointer");
    a.ui.input(Input::Move(x, y));
    a.ui.input(Input::Down);
    a.ui.input(Input::Up);
    assert!(!a.ui.is_expanded(id));
    assert_eq!(a.events().len(), 1);
    assert!(a.ui.selected(id).unwrap() > 7);
    a.see(id, |n| {
        assert_eq!(n.role(), Role::ComboBox);
        assert_eq!(n.label().as_deref(), Some("Thing"));
        assert_eq!(n.value().as_deref(), a.ui.text(id));
    });
    // Tab leaves the list and the box.
    a.ui.input(Input::Activate);
    a.ui.input(Input::Tab { reverse: false });
    assert_eq!((a.ui.focused(), a.ui.is_expanded(id)), (Some(below), false));
    // Removal also takes the open list away.
    a.ask(id, Action::Expand, None);
    let count = |ui: &Ui, v| ui.semantics(v, "").nodes.len();
    assert!(count(&a.ui, a.v) > 20);
    a.ui.remove(id);
    assert!(count(&a.ui, a.v) < 6 && a.ui.modal().is_none());
}

#[test]
fn submenus_open_by_resting_and_close_together() {
    let mut a = App::new();
    let file = a.build(|b| b.button("File").id());
    let deep = vec![MenuItem::new("Deep")];
    let recent = vec![MenuItem::new("a.txt"), MenuItem::new("More").submenu(deep)];
    let items = vec![
        MenuItem::new("New"),
        MenuItem::new("Recent").submenu(recent),
        MenuItem::new("Quit"),
    ];
    assert!(a.ui.open_menu(file, None, 120., items.clone()));
    let find = |a: &App, name: &str| {
        let tree = accesskit_consumer::Tree::new(a.ui.semantics(a.v, ""), true);
        let all = nodes(tree.state().root());
        let found = all.iter().find(|n| n.label().as_deref() == Some(name));
        found.and_then(|n| a.ui.resolve(n.locate().0.0))
    };
    let recent = find(&a, "Recent").unwrap();
    let (x, y) = a.center(recent);
    a.ui.input(Input::Move(x, y));
    let now = Instant::now();
    assert!(!a.ui.tick(now));
    let due = a.ui.deadline().unwrap();
    assert!(due > now && a.ui.tick(due));
    assert_eq!(a.ui.deadline(), None);
    let txt = find(&a, "a.txt").unwrap();
    let (r, s) = (a.ui.bounds(recent).unwrap(), a.ui.bounds(txt).unwrap());
    assert!(s.x >= r.x + r.w - 1. && s.x + s.w <= 400.);
    a.see(recent, |n| assert_eq!(n.data().is_expanded(), Some(true)));
    // Both levels react to the pointer.
    a.ui.input(Input::Move(s.x + 5., s.y + 5.));
    assert_eq!(a.ui.hovered(), Some(txt));
    let quit = find(&a, "Quit").unwrap();
    let (x, y) = a.center(quit);
    a.ui.input(Input::Move(x, y));
    a.ui.tick(now);
    let due = a.ui.deadline().unwrap();
    assert!(a.ui.tick(due) && find(&a, "a.txt").is_none());
    a.keys([Press::Right, Press::Down, Press::Right]);
    // The pointer still rests on another item, which means nothing now.
    assert_eq!(a.ui.deadline(), None);
    a.keys([Press::Left]);
    assert_eq!(a.ui.focused(), find(&a, "More"));
    a.keys([Press::Right, Press::Enter]);
    let path = vec![1, 1, 0];
    assert_eq!(a.events(), [Event::Chosen { id: file, path }]);
    assert!(!a.ui.is_expanded(file) && a.ui.modal().is_none());
    // Not outside the window, and without a place for it not at all.
    assert!(a.ui.open_menu(file, Some((399., 299.)), 120., items));
    let r = a.ui.bounds(find(&a, "Quit").unwrap()).unwrap();
    assert!(r.x + r.w <= 400. && r.y + r.h <= 300.);
    a.v = Viewport::new(200, 200, 1.).unwrap();
    a.layout();
    assert!(!a.ui.is_expanded(file), "a new window size closes it");
}

#[test]
fn tooltip_waits_and_never_takes_input() {
    let mut a = App::new();
    let (save, next) = a.build(|b| {
        let save = b.button("Save").tooltip("Write to disk").id();
        (save, b.button("Next").id())
    });
    a.see(save, |n| {
        assert_eq!(n.description().as_deref(), Some("Write to disk"))
    });
    let (x, y) = a.center(save);
    a.ui.input(Input::Move(x, y));
    let now = Instant::now();
    a.ui.tick(now);
    assert!(!a.ui.tick(now + Duration::from_millis(100)));
    assert_eq!(a.ui.tooltip(), None);
    let due = a.ui.deadline().unwrap();
    assert!(a.ui.tick(due));
    a.layout();
    assert_eq!((a.ui.tooltip(), a.ui.deadline()), (Some(save), None));
    let tree = a.ui.semantics(a.v, "");
    let tip = tree.nodes.iter().find(|n| n.1.role() == Role::Tooltip);
    let r = tip.unwrap().1.bounds().unwrap();
    assert!(r.x1 - r.x0 > 40. && r.y1 - r.y0 > 10. && r.x0 >= 0.);
    // It covers the next button, which can be used nevertheless.
    let (x, y) = a.center(next);
    assert!(f64::from(y) > r.y0 && f64::from(y) < r.y1);
    a.ui.input(Input::Move(x, y));
    assert_eq!((a.ui.hovered(), a.ui.tooltip()), (Some(next), None));
    // The keyboard shows it as well, and Escape hides it.
    a.ui.input(Input::Leave);
    a.ui.input(Input::Tab { reverse: true });
    a.ui.input(Input::Tab { reverse: true });
    while a.ui.focused() != Some(save) {
        a.ui.input(Input::Tab { reverse: false });
    }
    a.ui.tick(now);
    let due = a.ui.deadline().unwrap();
    assert!(a.ui.tick(due) && a.ui.tooltip() == Some(save));
    a.keys([Press::Escape]);
    assert_eq!(a.ui.tooltip(), None);
    a.ui.tick(due + Duration::from_secs(9));
    assert_eq!(a.ui.tooltip(), None, "stays away until aimed at again");
}

#[test]
fn dialogs_nest_keep_focus_and_answer_keys() {
    let mut a = App::new();
    let open = a.build(|b| b.button("Open").id());
    a.ui.input(Input::Focus(open));
    let dialog = a.ui.open_dialog("Delete?", Layout::column(8.));
    let (field, ok) = a.ui.build(dialog, |b| {
        let field = b.text_field("Reason", "").id();
        (field, b.button("OK").id())
    });
    assert!(a.ui.set_default(dialog, ok));
    a.layout();
    assert_eq!(a.ui.focused(), Some(field));
    let r = a.ui.bounds(dialog).unwrap();
    assert!((r.x + r.w * 0.5 - 200.).abs() < 1. && (r.y + r.h * 0.5 - 150.).abs() < 1.);
    a.see(dialog, |n| {
        assert_eq!((n.role(), n.is_modal()), (Role::Dialog, true));
        assert_eq!(n.label().as_deref(), Some("Delete?"));
    });
    for _ in 0..3 {
        a.ui.input(Input::Tab { reverse: false });
        assert!([field, ok].contains(&a.ui.focused().unwrap()));
    }
    a.ui.input(Input::Focus(field));
    let answer = a.ui.key(Press::Enter).unwrap();
    assert_eq!(answer.activated, Some(ok));
    a.click(open);
    a.events();
    a.ui.input(Input::Focus(field));
    // A combo box list and a second dialog above the first.
    let inner = a.ui.open_dialog("Really?", Layout::column(8.));
    let combo =
        a.ui.build(inner, |b| b.combo_box("Why", ["A", "B"], None).id());
    a.layout();
    a.ui.input(Input::Activate);
    assert!(a.ui.is_expanded(combo));
    a.keys([Press::Down, Press::Enter]);
    assert_eq!(
        a.events(),
        [Event::Selected {
            id: combo,
            index: 0
        }]
    );
    assert_eq!(a.ui.focused(), Some(combo));
    a.keys([Press::Escape]);
    assert_eq!(a.events(), [Event::Dismissed(inner)]);
    a.v = Viewport::new(500, 400, 1.).unwrap();
    a.layout();
    let r = a.ui.bounds(inner).unwrap();
    assert!((r.x + r.w * 0.5 - 250.).abs() < 1.);
    assert!(a.ui.remove(inner));
    assert_eq!(a.ui.focused(), Some(field));
    assert!(a.ui.close_dialog(dialog) && !a.ui.close_dialog(dialog));
    assert_eq!((a.ui.focused(), a.ui.modal()), (Some(open), None));
    assert_eq!(a.ui.semantics(a.v, "").nodes.len(), 3);
}

#[test]
fn splitter_resizes_its_target() {
    let mut a = App::new();
    let (left, split, right, bar) = a.build(|b| {
        let row = Layout::row(0.);
        b.group(row, |b| {
            let left = b.label("L").width(100.).id();
            let split = b.splitter(left, Axis::Horizontal, 50. ..=200.).id();
            b.label("M").grow();
            let right = b.ui().label("R", 14., Align::Start);
            let bar = b.splitter(right, Axis::Horizontal, 20. ..=90.).id();
            b.add(right).width(60.);
            (left, split, right, bar)
        })
    });
    let width = |a: &App, id| a.ui.bounds(id).unwrap().w;
    let (x, y) = a.center(split);
    a.ui.input(Input::Move(x, y));
    assert_eq!(a.ui.resizing(), Some(Axis::Horizontal));
    a.ui.input(Input::Down);
    for (to, w) in [(x + 30., 130.), (x + 300., 200.), (x - 10., 90.)] {
        a.ui.input(Input::Move(to, y));
        a.layout();
        assert_eq!(width(&a, left), w);
    }
    a.ui.input(Input::Up);
    assert_eq!(
        a.events(),
        [Event::Changed {
            id: split,
            value: 90.
        }]
    );
    a.keys([Press::Right]);
    assert_eq!(width(&a, left), 100.);
    // The target on the other side grows to the left.
    a.ui.input(Input::Focus(bar));
    a.keys([Press::Left]);
    assert_eq!((width(&a, right), a.ui.value(bar)), (70., Some(70.)));
    a.ui.set_direction(Direction::RightToLeft);
    a.layout();
    a.keys([Press::Left]);
    assert_eq!(width(&a, right), 60.);
    a.ui.input(Input::Focus(split));
    a.keys([Press::Left, Press::End]);
    assert_eq!(width(&a, left), 200.);
    a.see(split, |n| {
        assert_eq!((n.role(), n.numeric_value()), (Role::Splitter, Some(200.)));
    });
    a.ask(split, Action::Decrement, None);
    assert_eq!(a.ui.value(split), Some(190.));
    a.ui.remove(left);
    assert_eq!(a.ui.value(split), None);
    assert!(!a.ui.set_value(split, 60.));
}

fn files() -> Vec<TreeItem> {
    vec![
        TreeItem::new(10, 0, "src"),
        TreeItem::new(11, 1, "ui"),
        TreeItem::new(12, 2, "lib.rs"),
        TreeItem::new(13, 1, "main.rs"),
        TreeItem::new(14, 0, "target").branch(),
        TreeItem::new(15, 0, "Zoo"),
    ]
}
#[test]
fn tree_view_by_keyboard() {
    let mut a = App::new();
    let id = a.build(|b| b.tree_view("Files", files()).id());
    a.ui.input(Input::Tab { reverse: false });
    assert_eq!(a.ui.focused(), Some(id));
    a.keys([
        Press::Down,
        Press::Right,
        Press::Right,
        Press::Right,
        Press::Right,
    ]);
    let selected = |index| Event::Selected { id, index };
    let expanded = |index, open| Event::Expanded { id, index, open };
    let expected = [
        selected(0),
        expanded(0, true),
        selected(1),
        expanded(1, true),
        selected(2),
    ];
    assert_eq!(a.events(), expected);
    a.keys([
        Press::Right,
        Press::Left,
        Press::Left,
        Press::Left,
        Press::Left,
    ]);
    let expected = [
        selected(1),
        expanded(1, false),
        selected(0),
        expanded(0, false),
    ];
    assert_eq!(a.events(), expected);
    a.keys([Press::Left, Press::Char('z'), Press::Enter]);
    let chosen = Event::Chosen { id, path: vec![5] };
    assert_eq!(a.events(), [selected(5), chosen]);
    // Without children yet, the application can load them.
    a.keys([Press::Up, Press::Right, Press::Right]);
    assert_eq!(a.events(), [selected(4), expanded(4, true)]);
    let mut more = files();
    more.insert(0, TreeItem::new(9, 0, "docs"));
    more.insert(6, TreeItem::new(20, 1, "debug"));
    assert!(a.ui.set_items(id, more));
    assert_eq!((a.ui.selected(id), a.ui.is_open(id, 5)), (Some(5), true));
    a.keys([Press::Right]);
    assert_eq!(a.events(), [selected(6)]);
    // Closing around the selection moves it out.
    a.ui.set_open(id, 1, true);
    a.ui.select(id, Some(3));
    assert!(a.ui.is_open(id, 2), "shows what is selected");
    a.keys([Press::Home, Press::End]);
    assert_eq!(a.ui.selected(id), Some(7));
}
#[test]
fn tree_view_rows_scrolling_and_semantics() {
    let mut a = App::new();
    let id = a.build(|b| b.tree_view("Files", files()).id());
    let rows = |a: &App| -> Vec<(String, Id)> {
        let tree = accesskit_consumer::Tree::new(a.ui.semantics(a.v, ""), true);
        let all = nodes(tree.state().root());
        let rows = all.iter().filter(|n| n.role() == Role::TreeItem);
        rows.map(|n| {
            let id = a.ui.resolve(n.locate().0.0).unwrap();
            (n.label().unwrap(), id)
        })
        .collect()
    };
    let shown = rows(&a);
    assert_eq!(shown.len(), 3);
    let src = shown[0].1;
    a.see(src, |n| {
        assert_eq!(n.data().is_expanded(), Some(false));
        assert_eq!(
            (n.data().level(), n.data().size_of_set()),
            (Some(1), Some(3))
        );
    });
    // The sign opens, the text selects, and the tree keeps the focus.
    let r = a.ui.bounds(src).unwrap();
    a.click_at(r.x + 10., r.y + 10.);
    assert_eq!(
        a.events(),
        [Event::Expanded {
            id,
            index: 0,
            open: true
        }]
    );
    assert_eq!(rows(&a).len(), 5);
    let main = rows(&a)[2].1;
    a.click(main);
    assert_eq!(a.events(), [Event::Selected { id, index: 3 }]);
    assert_eq!(a.ui.focused(), Some(id));
    a.see(id, |n| {
        assert_eq!(
            (n.role(), n.label().as_deref()),
            (Role::Tree, Some("Files"))
        );
        assert!(n.is_focused() || n.data().active_descendant().is_some());
    });
    a.ask(src, Action::Collapse, None);
    let expected = [
        Event::Expanded {
            id,
            index: 0,
            open: false,
        },
        Event::Selected { id, index: 0 },
    ];
    assert_eq!(a.events(), expected);

    let many = (0..5000).map(|i| TreeItem::new(i, 0, format!("Row {i}")));
    a.ui.set_items(id, many.collect());
    assert!(rows(&a).len() < 20, "only what is on screen exists");
    a.ui.input(Input::Move(100., 100.));
    assert!(a.ui.wheel(1e4) && rows(&a)[0].0 != "Row 0");
    a.keys([Press::End]);
    assert_eq!(rows(&a).last().unwrap().0, "Row 4999");
    let r = a.ui.bounds(id).unwrap();
    let last = a.ui.bounds(rows(&a).last().unwrap().1).unwrap();
    assert!(last.y + last.h <= r.y + r.h + 0.5);
    // Scroll bar at the end.
    a.ui.input(Input::Move(r.x + r.w - 5., r.y + r.h - 5.));
    a.ui.input(Input::Down);
    a.ui.input(Input::Move(r.x + r.w - 5., r.y - 50.));
    a.ui.input(Input::Up);
    assert_eq!(rows(&a)[0].0, "Row 0");
    a.v = Viewport::new(400, 60, 1.).unwrap();
    a.layout();
    assert!(rows(&a).len() < 5);
}

#[test]
fn forms_put_captions_first() {
    let mut a = App::new();
    let (name, size) = a.build(|b| {
        b.form(|b| {
            let name = b.text_field("Name", "").id();
            (name, b.radio_group("Size", ["S", "M"], None).id())
        })
    });
    let r = a.ui.bounds(name).unwrap();
    assert!(r.x > 30. && r.w > 200.);
    let option = a.ui.children(size).next().unwrap();
    assert_eq!(a.ui.bounds(option).unwrap().x, r.x);
    a.ui.input(Input::Tab { reverse: false });
    assert_eq!(a.ui.focused(), Some(name));
    a.ui.input(Input::Tab { reverse: false });
    assert_eq!(a.ui.focused(), Some(option));
}

/// Pages keep their distance to the window, and only once.
#[test]
fn pages_have_padding() {
    let mut a = App::new();
    let deep = a.build(|b| {
        b.column(|b| b.column(|b| b.label("Deep").layout(|l| l.align_self = None).id()))
    });
    let r = a.ui.bounds(deep).unwrap();
    assert_eq!((r.x, r.y, r.w), (16., 16., 400. - 32.));
    let bare = a.ui.group(Rect::default());
    a.ui.set_parent(bare, Some(a.page));
    a.ui.build(bare, |_| {});
    assert_eq!(a.ui.layout_of(bare).unwrap().padding, Edges::default());
}

/// The ring of the focus must not touch the text.
#[test]
fn focus_ring_leaves_the_text_alone() {
    let mut a = App::new();
    let (ids, group) = a.build(|b| {
        let ids = vec![
            b.checkbox("Check mm", true).id(),
            b.switch("Switch mm", true).id(),
            b.link("Link mm").id(),
        ];
        let group = b.radio_group("R", ["One mm"], None);
        let group = group.layout(|l| l.align_self = Some(Place::Start)).id();
        (ids, group)
    });
    let radio = a.ui.children(group).next().unwrap();
    let mut shot = |ui: &Ui| {
        let mut pixels = vec![0; 400 * 300];
        let scene = ui.scene(a.v, &mut a.text);
        scene.paint(&mut pixels, scene.bounds()).unwrap();
        pixels
    };
    let plain = shot(&a.ui);
    for id in ids.into_iter().chain([radio]) {
        while a.ui.focused() != Some(id) {
            a.ui.input(Input::Tab { reverse: false });
        }
        let focused = shot(&a.ui);
        let r = a.ui.bounds(id).unwrap();
        let empty = plain[(r.y as usize + 1) * 400 + r.x as usize + r.w as usize / 2];
        let mut ring = 0;
        for i in (0..plain.len()).filter(|&i| focused[i] != plain[i]) {
            assert_eq!(plain[i], empty, "ring over content of {r:?}");
            ring += 1;
        }
        assert!(ring > 100);
    }
}

#[test]
fn links_and_progress() {
    let mut a = App::new();
    let (link, bar) = a.build(|b| {
        let link = b.link("Help").id();
        (link, b.progress("Copying", Some(0.25)).id())
    });
    assert_eq!(a.click(link).activated, Some(link));
    assert_eq!(a.events(), [Event::Activated(link)]);
    a.see(link, |n| assert_eq!(n.role(), Role::Link));
    a.see(bar, |n| {
        assert_eq!(n.role(), Role::ProgressIndicator);
        assert_eq!(n.numeric_value(), Some(25.));
        assert_eq!(n.label().as_deref(), Some("Copying"));
    });
    assert!(a.ui.set_progress(bar, Some(7.)) && !a.ui.set_progress(bar, Some(1.)));
    assert!(a.ui.set_progress(bar, None));
    a.see(bar, |n| assert_eq!(n.numeric_value(), None));
    assert!(!a.ui.set_progress(link, None));
}

/// Nothing the library adds by itself is announced in English when the
/// application replaced its strings.
#[test]
fn announces_only_given_words() {
    let mut a = App::new();
    let mut strings = Strings::default();
    strings.scroll_bar = "~leiste".into();
    a.ui.set_strings(strings);
    let combo = a.build(|b| {
        b.form(|b| {
            b.text_field("~", "~");
            b.password("~");
            b.number_field("~", 0. ..=9., 1., 1.);
            b.slider("~", 0. ..=9., 1., 1.);
            b.radio_group("~", ["~"], Some(0));
            b.checkbox("~", true);
            b.switch("~", true).tooltip("~");
        });
        b.tab_bar(["~"], 0);
        b.progress("~", None);
        let many = (0..90).map(|i| TreeItem::new(i, 0, "~")).collect();
        b.tree_view("~", many);
        b.scroll(|b| {
            for _ in 0..30 {
                b.link("~");
            }
        });
        b.combo_box("~", ["~"], Some(0)).id()
    });
    a.ask(combo, Action::Expand, None);
    a.ui.open_dialog("~", Layout::default());
    let mut bars = 0;
    for (id, node) in a.ui.semantics(a.v, "~").nodes {
        bars += usize::from(node.label() == Some("~leiste"));
        for text in [node.label(), node.description(), node.placeholder()] {
            let own = text.is_none_or(|t| t.starts_with('~') || t.is_empty());
            assert!(own, "{id:?} announces {text:?}");
        }
    }
    assert!(bars >= 1);
}

#[test]
fn every_widget_draws_something_in_both_directions() {
    let mut a = App::new();
    a.v = Viewport::new(400, 400, 1.).unwrap();
    let ids = a.build(|b| {
        vec![
            b.checkbox("Check", true).id(),
            b.switch("Switch", true).id(),
            b.radio_group("R", ["A", "B"], Some(1)).id(),
            b.slider("S", 0. ..=1., 0., 0.5).id(),
            b.number_field("N", 0. ..=9., 1., 1.).id(),
            b.combo_box("C", ["One"], Some(0)).id(),
            b.link("Link").id(),
            b.progress("P", Some(0.5)).id(),
            b.tab_bar(["T1", "T2"], 0).id(),
        ]
    });
    for direction in [Direction::LeftToRight, Direction::RightToLeft] {
        a.ui.set_direction(direction);
        a.layout();
        let mut pixels = vec![0; 400 * 400];
        let scene = a.ui.scene(a.v, &mut a.text);
        scene.paint(&mut pixels, scene.bounds()).unwrap();
        for id in &ids {
            let r = a.ui.bounds(*id).unwrap();
            let mut colors: Vec<u32> = (r.y as usize..(r.y + r.h) as usize)
                .flat_map(|y| (r.x as usize..(r.x + r.w) as usize).map(move |x| y * 400 + x))
                .map(|i| pixels[i])
                .collect();
            colors.sort_unstable();
            colors.dedup();
            assert!(colors.len() > 2, "{r:?}");
        }
    }
}

fn pixels(a: &mut App) -> Vec<u32> {
    let (w, h) = a.v.size();
    let mut pixels = vec![0; (w * h) as usize];
    let scene = a.ui.scene(a.v, &mut a.text);
    scene.paint(&mut pixels, scene.bounds()).unwrap();
    pixels
}
fn icon() -> Image {
    Image::mask(8, 8, vec![255; 64], [0, 0, 0, 255]).unwrap()
}

#[test]
fn shadow_reaches_out_and_belongs_to_the_damage() {
    let mut a = App::new();
    let area = a.ui.group(Rect::new(0., 0., 300., 120.));
    let card =
        a.ui.panel(Rect::new(100., 50., 50., 40.), Paint::ACCENT, 6.);
    a.ui.set_parent(card, Some(area));
    let plain = pixels(&mut a);
    a.ui.take_damage(a.v);
    let shadow = Shadow {
        blur: 10.,
        offset: (5., 30.),
        paint: Paint(Ink::Rgb(0xff0000), 255),
    };
    let look = Look {
        shadow: Some(shadow),
        ..Default::default()
    };
    assert!(a.ui.set_look(card, look) && !a.ui.set_look(card, look));
    // From the top of the card to the end of the shadow.
    let whole = Rect::new(95., 50., 70., 80.);
    assert_eq!(a.ui.take_damage(a.v), Some(whole));
    let with = pixels(&mut a);
    let changed: Vec<usize> = (0..with.len()).filter(|&i| with[i] != plain[i]).collect();
    assert!(changed.iter().any(|i| i / 400 > 100));
    assert!(
        changed.iter().all(|i| i / 400 < 120),
        "cut off at the parent"
    );
    // Still there when the card itself is scrolled out of its parent.
    a.ui.set_bounds(card, Rect::new(100., -41., 50., 40.));
    assert_ne!(pixels(&mut a)[8 * 400 + 125], plain[8 * 400 + 125]);
    a.ui.set_bounds(card, Rect::new(100., 50., 50., 40.));
    a.ui.take_damage(a.v);
    a.ui.remove(card);
    assert_eq!(a.ui.take_damage(a.v), Some(whole));
    let broken = Look {
        radius: Some(f32::NAN),
        ..look
    };
    assert!(!a.ui.set_look(area, broken));
}

#[test]
fn images_and_icon_buttons_have_names() {
    let mut a = App::new();
    let (photo, line, close, save) = a.build(|b| {
        (
            b.image(icon(), "Photo").id(),
            b.image(icon(), "").id(),
            b.icon_button(icon(), "Close").id(),
            b.button("Save").icon(icon()).id(),
        )
    });
    assert_eq!(a.ui.bounds(photo).map(|r| (r.w, r.h)), Some((8., 8.)));
    a.see(photo, |n| {
        let found = (n.role(), n.label());
        assert_eq!(found, (Role::Image, Some("Photo".into())));
    });
    a.see(line, |n| {
        assert_eq!((n.role(), n.label()), (Role::GenericContainer, None))
    });
    a.see(close, |n| {
        let found = (n.role(), n.label(), n.description());
        assert_eq!(found, (Role::Button, Some("Close".into()), None));
    });
    assert_eq!(a.click(close).activated, Some(close));
    a.ui.input(Input::Leave);
    let r = a.ui.bounds(close).unwrap();
    assert_eq!((r.w, r.h), (30., 30.));
    let foreground = 0xff00_0000 | a.ui.theme.foreground;
    let icons = |pixels: &[u32], r: Rect| {
        let color = |p: &u32| (*p | 0xff00_0000) == foreground;
        let rows = pixels.chunks(400).skip(r.y as usize).take(r.h as usize);
        let hits = rows.flat_map(|row| row[r.x as usize..(r.x + r.w) as usize].iter());
        hits.filter(|p| color(p)).count()
    };
    // Masks take the color of the text.
    let shot = pixels(&mut a);
    assert!(icons(&shot, r) >= 18 * 18 - 80);
    // The icon stands before the text and the button has room for both.
    let r = a.ui.bounds(save).unwrap();
    let half = |r: Rect, x| Rect::new(x, r.y, r.w * 0.4, r.h);
    assert!(icons(&shot, half(r, r.x)) > icons(&shot, half(r, r.x + r.w * 0.6)));
    a.ui.set_direction(Direction::RightToLeft);
    a.layout();
    let shot = pixels(&mut a);
    let r = a.ui.bounds(save).unwrap();
    assert!(icons(&shot, half(r, r.x)) < icons(&shot, half(r, r.x + r.w * 0.6)));
    // Both ways to fill bounds of another shape.
    let r = Rect::new(200., 200., 100., 50.);
    a.ui.set_layout(photo, None);
    a.ui.set_parent(photo, None);
    a.ui.set_bounds(photo, r);
    a.ui.set_image_style(photo, Fit::Contain, Some(Paint::TEXT));
    let contain = icons(&pixels(&mut a), r);
    assert!((2000..=2500).contains(&contain), "{contain}");
    assert!(a.ui.set_image_style(photo, Fit::Cover, Some(Paint::TEXT)));
    assert!(icons(&pixels(&mut a), r) >= 4900);
}

#[test]
fn assistive_technology_opens_and_closes_submenus() {
    let mut a = App::new();
    let owner = a.build(|b| b.button("File").id());
    let deep = vec![MenuItem::new("Deep")];
    let sub = vec![MenuItem::new("Inner").submenu(deep), MenuItem::new("X")];
    let items = vec![MenuItem::new("New"), MenuItem::new("Recent").submenu(sub)];
    a.ui.open_menu(owner, None, 150., items);
    a.layout();
    let find = |a: &App, name: &str| {
        let update = a.ui.semantics(a.v, "App");
        let mut nodes = update.nodes.into_iter();
        nodes.find(|n| n.1.role() == Role::MenuItem && n.1.label() == Some(name))
    };
    let (recent, node) = find(&a, "Recent").unwrap();
    assert!(node.supports_action(Action::Expand) && !node.supports_action(Action::Collapse));
    assert!(a.ui.perform(Action::Expand, recent, None).response.changed);
    a.layout();
    let (recent, node) = find(&a, "Recent").unwrap();
    assert_eq!(node.is_expanded(), Some(true));
    assert!(node.supports_action(Action::Collapse));
    let inner = find(&a, "Inner").unwrap().0;
    a.ui.perform(Action::Expand, inner, None);
    a.layout();
    assert!(find(&a, "Deep").is_some());
    a.ui.perform(Action::Collapse, recent, None);
    a.layout();
    assert!(find(&a, "Inner").is_none() && find(&a, "New").is_some());
}

#[test]
fn nothing_is_typed_behind_a_menu() {
    let mut a = App::new();
    let (field, other) = a.build(|b| (b.text_field("Name", "ab").id(), b.button("More").id()));
    for owner in [field, other] {
        a.ui.input(Input::Focus(field));
        a.ui.edit(Edit::Preedit("x", None), false);
        assert_eq!(a.ui.editing(), Some(field));
        assert!(a.ui.open_menu(owner, None, 90., vec![MenuItem::new("A").enabled(false)]));
        assert_eq!(a.ui.editing(), None);
        assert!(!a.ui.edit(Edit::Insert("y"), false));
        a.ui.close_popups();
        assert_eq!(a.ui.editing(), Some(field));
        // The composition ended with the menu.
        assert!(!a.ui.edit(Edit::Cancel, false));
        assert_eq!(a.ui.text(field), Some("ab"));
    }
}

#[test]
fn what_scrolls_has_a_height_in_rows_and_forms() {
    let mut a = App::new();
    let items = || (0..30).map(|i| TreeItem::new(i, 0, "Item")).collect();
    let (row, tree, list, form) = a.build(|b| {
        let layout = Layout {
            height: 150.0.into(),
            ..Layout::row(4.)
        };
        let (row, tree, list) = b.group(layout, |b| {
            let row = b.parent();
            let tree = b.tree_view("Files", items()).id();
            let list = b.scroll(|b| {
                for _ in 0..30 {
                    b.label("Line");
                }
                b.parent()
            });
            (row, tree, list)
        });
        (
            row,
            tree,
            list,
            b.form(|b| b.tree_view("More", items()).id()),
        )
    });
    let height = |id| a.ui.bounds(id).unwrap().h;
    assert_eq!(
        (height(row), height(tree), height(list)),
        (150., 150., 150.)
    );
    assert!(height(form) >= 72.);
}

#[test]
fn dialogs_start_at_the_default_button_or_first_text() {
    for (field, answer) in [(false, 1), (true, 2)] {
        let mut a = App::new();
        let dialog = a.ui.open_dialog("Sure?", Layout::column(8.));
        let ids = a.ui.build(dialog, |b| {
            let text = field.then(|| b.text_field("Why", "").id());
            let ids = [b.button("Cancel").id(), b.button("Delete").id()];
            b.ui().set_default(dialog, ids[1]);
            [ids[0], ids[1], text.unwrap_or(ids[0])]
        });
        a.layout();
        assert_eq!(a.ui.focused(), Some(ids[answer]));
        // Hosts activate a focused button themselves.
        let answer = a.ui.key(Press::Enter);
        let answer = answer.unwrap_or_else(|| a.ui.input(Input::Activate));
        assert_eq!(answer.activated, Some(ids[1]));
    }
}

/// As in WCAG.
fn contrast(a: u32, b: u32) -> f32 {
    let light = |c: u32| {
        let part = |s: u32| ((c >> s & 255) as f32 / 255.).powf(2.2);
        0.2126 * part(16) + 0.7152 * part(8) + 0.0722 * part(0) + 0.05
    };
    let (a, b) = (light(a), light(b));
    a.max(b) / a.min(b)
}

#[test]
fn buttons_rings_and_dialogs_stand_out_in_all_themes() {
    for theme in [Theme::DARK, Theme::LIGHT, Theme::CONTRAST] {
        let mut a = App::new();
        a.ui.theme = theme;
        let dialog = a.ui.open_dialog("Sure?", Layout::row(8.));
        let (plain, accent) = a.ui.build(dialog, |b| {
            let plain = b.button("Cancel").id();
            (plain, b.button("Delete").accent().id())
        });
        a.layout();
        a.ui.input(Input::Tab { reverse: false });
        assert_eq!(a.ui.focused(), Some(accent));
        a.layout();
        let shot = pixels(&mut a);
        // Colors on the way from the left into the middle of a control.
        let way = |id, from: i32, to: i32| {
            let r = a.ui.bounds(id).unwrap();
            let (x, y) = (r.x.round() as i32, (r.y + r.h * 0.5) as i32);
            let mut found: Vec<u32> = Vec::new();
            for x in x + from..x + to {
                let color = shot[(y * 400 + x) as usize] & 0xffffff;
                if found.last() != Some(&color) {
                    found.push(color);
                }
            }
            found
        };
        let button = way(plain, -2, 6);
        assert!(button.len() >= 3, "border and face: {button:x?}");
        let edge = way(dialog, -2, 3);
        assert!(edge.len() >= 3, "border: {edge:x?}");
        let ring = way(accent, -4, 7);
        // Outside, ring, gap and button, maybe with blended pixels between.
        let place = |color| ring.iter().position(|&c| c == color).unwrap();
        let (line, gap) = (place(theme.focus), place(theme.background));
        assert!(0 < line && line < gap && gap < place(theme.accent));
        for next_to in [ring[0], theme.background] {
            assert!(contrast(next_to, theme.focus) >= 3., "{ring:x?}");
        }
        assert!(contrast(theme.background, theme.accent) >= 3.);
    }
}

#[test]
fn an_open_submenu_marks_its_item() {
    let mut a = App::new();
    let owner = a.build(|b| b.button("File").id());
    let sub = vec![MenuItem::new("One")];
    let items = vec![MenuItem::new("A"), MenuItem::new("Recent").submenu(sub)];
    a.ui.open_menu(owner, Some((20., 100.)), 120., items);
    a.keys([Press::Down]);
    let before = pixels(&mut a);
    a.keys([Press::Down, Press::Right]);
    let after = pixels(&mut a);
    // Below the first row, left of the text of the second.
    let at = (100 + 5 + 30 + 15) * 400 + 20 + 12;
    assert_ne!(before[at], after[at]);
}

#[test]
fn the_ring_of_a_tree_lies_above_its_rows() {
    let mut a = App::new();
    let tree = a.build(|b| {
        let items = (0..30).map(|i| TreeItem::new(i, 0, "Item"));
        b.tree_view("Files", items.collect()).id()
    });
    a.ui.input(Input::Tab { reverse: false });
    assert_eq!(a.ui.focused(), Some(tree));
    a.keys([Press::Down, Press::Down]);
    let shot = pixels(&mut a);
    let r = a.ui.bounds(tree).unwrap();
    let focus = a.ui.theme.focus;
    for y in r.y as usize + 6..(r.y + r.h) as usize - 6 {
        for x in [r.x as usize, (r.x + r.w) as usize - 1] {
            assert_eq!(shot[y * 400 + x] & 0xffffff, focus, "{x} {y}");
        }
    }
}

#[test]
fn text_scale_changes_text_and_natural_sizes() {
    let mut a = App::new();
    let (label, button, field, fixed, tree) = a.build(|b| {
        let items = (0..30).map(|i| TreeItem::new(i, 0, "Item"));
        (
            b.label("Some words").id(),
            b.button("Save").id(),
            b.text_field("Name", "value").id(),
            b.button("Fixed").height(40.).id(),
            b.tree_view("Files", items.collect()).id(),
        )
    });
    let heights = |a: &App| [label, button, field, fixed].map(|id| a.ui.bounds(id).unwrap().h);
    let rows = |a: &App| {
        let update = a.ui.semantics(a.v, "App");
        let mut rows = update.nodes.iter().filter(|n| n.1.role() == Role::TreeItem);
        let row = rows.next().unwrap().1.bounds().unwrap();
        (row.y1 - row.y0).round()
    };
    let (before, row, shot) = (heights(&a), rows(&a), pixels(&mut a));
    assert!(a.ui.set_text_scale(2.));
    a.layout();
    assert!(a.ui.take_damage(a.v).is_some());
    let after = heights(&a);
    assert_eq!(after[3], 40.);
    assert!(after[0] >= before[0] * 1.9, "{before:?} {after:?}");
    assert!(after[1] >= before[1] + 18. && after[2] >= before[2] + 18.);
    assert_eq!((row, rows(&a)), (24., 48.));
    a.ui.open_menu(button, None, 60., vec![MenuItem::new("A")]);
    a.layout();
    let item = a.ui.semantics(a.v, "").nodes;
    let item = item.iter().find(|n| n.1.role() == Role::MenuItem).unwrap();
    let r = item.1.bounds().unwrap();
    assert_eq!((r.y1 - r.y0, r.x1 - r.x0), (60., 110.));
    // Back to where it was, pixel by pixel.
    assert!(a.ui.set_text_scale(1.));
    a.layout();
    assert!(!a.ui.is_expanded(button));
    assert_eq!(heights(&a), before);
    assert!(pixels(&mut a) == shot);
    assert!(a.ui.set_text_scale(99.) && a.ui.text_scale() == 4. && tree != label);
}

#[test]
fn a_letter_without_a_match_leaves_the_menu_open() {
    let mut a = App::new();
    let owner = a.build(|b| b.button("File").id());
    a.ui.open_menu(owner, None, 90., vec![MenuItem::new("New")]);
    a.layout();
    a.ui.key(Press::Char('x'));
    assert!(a.ui.is_expanded(owner));
    assert!(a.ui.key(Press::Escape).is_some());
    assert!(!a.ui.is_expanded(owner));
}

#[test]
fn text_moves_to_the_side() {
    let mut u = Ui::default();
    let v = Viewport::new(200, 40, 1.).unwrap();
    let id = u.button("Row", Style::Flat);
    u.set_bounds(id, Rect::new(0., 0., 200., 30.));
    u.take_damage(v);
    u.set_align(id, Align::Center);
    assert_eq!(u.take_damage(v), None, "as before");
    u.set_align(id, Align::Start);
    assert_eq!(u.take_damage(v), Some(Rect::new(0., 0., 200., 30.)));
    let mut pixels = vec![0; 200 * 40];
    let scene = u.scene(v, &mut Text::default());
    scene.paint(&mut pixels, scene.bounds()).unwrap();
    let drawn = |x: std::ops::Range<usize>| {
        x.into_iter()
            .any(|x| (0..30).any(|y| pixels[y * 200 + x] != u.theme.background))
    };
    assert!(drawn(8..40) && !drawn(60..200));
}
