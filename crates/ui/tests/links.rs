//! Links in text, colors behind it, and fields that grow and submit.
use nativyra_ui::*;
use std::sync::Arc;

fn link(range: std::ops::Range<usize>, to: &str) -> Span {
    Span {
        link: Some(to.into()),
        underline: true,
        ..Span::new(range)
    }
}
struct App {
    ui: Ui,
    text: Text,
    v: Viewport,
    id: Id,
}
impl App {
    fn new(text: &str, spans: Vec<Span>) -> Self {
        let mut ui = Ui::default();
        let id = ui.rich_text(text, spans).unwrap();
        ui.set_bounds(id, Rect::new(20., 30., 200., 300.));
        let v = Viewport::new(600, 600, 1.5).unwrap();
        let mut text = Text::default();
        ui.layout(&mut text, v);
        Self { ui, text, v, id }
    }
    fn press(&mut self, x: f32, y: f32, clicks: u32) {
        self.ui.input(Input::Move(x, y));
        self.ui.input(Input::Down);
        self.ui.click_at(&mut self.text, self.v, x, clicks, false);
    }
    fn release(&mut self, x: f32, y: f32) -> Option<Arc<str>> {
        self.ui.input(Input::Move(x, y));
        self.ui.caret_at(&mut self.text, self.v, x, true);
        self.ui.input(Input::Up);
        self.followed()
    }
    fn followed(&mut self) -> Option<Arc<str>> {
        let mut found = None;
        while let Some(event) = self.ui.next_event() {
            if let Event::Followed { id, link } = event {
                assert!(id == self.id && found.replace(link).is_none());
            }
        }
        found
    }
}

#[test]
fn clicking_a_link_follows_it_and_selecting_does_not() {
    let mut a = App::new("first\nmore words", vec![link(0..5, "a"), link(6..10, "b")]);
    let line = 14. * 1.4;
    let (one, two) = (30. + line * 0.5, 30. + line * 1.5);
    a.ui.input(Input::Move(25., one));
    assert_eq!(a.ui.cursor(), Cursor::Hand);
    a.press(25., one, 1);
    assert_eq!(a.release(26., one).as_deref(), Some("a"));
    // An unsteady hand moves over a whole letter and still clicks.
    a.press(25., one, 1);
    assert_eq!(a.release(28.5, one + 1.).as_deref(), Some("a"));
    assert_eq!(a.ui.selected_text().unwrap_or_default(), "");
    a.press(25., two, 1);
    assert_eq!(a.release(25., two).as_deref(), Some("b"));
    // Beside the text, released elsewhere, dragged over it, clicked twice.
    a.ui.input(Input::Move(190., one));
    assert_eq!(a.ui.cursor(), Cursor::Text);
    a.press(190., one, 1);
    assert_eq!(a.release(190., one), None);
    a.press(25., one, 1);
    assert_eq!(a.release(25., two), None);
    a.press(22., one, 1);
    assert_eq!(a.release(45., one), None);
    assert!(a.ui.selected_text().is_some_and(|s| !s.is_empty()));
    a.press(25., one, 2);
    a.ui.input(Input::Up);
    assert_eq!(a.followed(), None);
    assert_eq!(a.ui.selected_text(), Some("first"));
}

#[test]
fn tab_visits_links_and_enter_follows() {
    let mut a = App::new("one two three", vec![link(8..13, "3"), link(0..3, "1")]);
    let before = a.ui.button("Before", Style::Normal);
    a.ui.set_bounds(before, Rect::new(0., 0., 50., 20.));
    a.ui.input(Input::Focus(before));
    let tab = |a: &mut App, reverse| {
        a.ui.input(Input::Tab { reverse });
        a.ui.selected_text().unwrap_or("-").to_owned()
    };
    assert_eq!(tab(&mut a, false), "one");
    a.ui.key(Press::Enter);
    assert_eq!(a.followed().as_deref(), Some("1"));
    assert_eq!(tab(&mut a, false), "three");
    a.ui.key(Press::Enter);
    assert_eq!(a.followed().as_deref(), Some("3"));
    assert_eq!(tab(&mut a, false), "-");
    assert_eq!(a.ui.focused(), Some(before));
    assert_eq!(tab(&mut a, true), "three");
    assert_eq!(tab(&mut a, true), "one");
    assert_eq!(tab(&mut a, true), "-");
    // Text without links is no stop.
    a.ui.set_spans(a.id, vec![]);
    assert_eq!(tab(&mut a, false), "-");
    assert_eq!(a.ui.focused(), Some(before));
}

#[test]
fn a_background_is_painted_behind_its_part_only() {
    let mut a = App::new("aaaa bbbb", vec![]);
    let shot = |a: &mut App| {
        let mut pixels = vec![0; 600 * 600];
        let scene = a.ui.scene(a.v, &mut a.text);
        scene.paint(&mut pixels, scene.bounds()).unwrap();
        pixels
    };
    let plain = shot(&mut a);
    let marked = Span {
        background: Some(Paint(Ink::Rgb(0xff0000), 255)),
        ..Span::new(5..9)
    };
    assert!(a.ui.set_spans(a.id, vec![marked]));
    a.ui.layout(&mut a.text, a.v);
    let red = shot(&mut a);
    let changed: Vec<_> = (0..plain.len()).filter(|&i| plain[i] != red[i]).collect();
    let left = changed.iter().map(|i| i % 600).min().unwrap();
    assert!(changed.len() > 200 && left > 30 + 30, "{left}");
}

#[test]
fn a_field_grows_with_its_text_and_submits() {
    let (mut ui, mut text) = (Ui::default(), Text::default());
    let v = Viewport::new(300, 400, 1.).unwrap();
    let page = ui.group(Rect::default());
    let id = ui.build(page, |b| {
        b.label("").grow();
        b.text_area("Message", "").id()
    });
    assert!(ui.set_lines(id, 1..=4) && ui.set_submits(id, true));
    #[allow(clippy::reversed_empty_ranges)]
    let empty = 3..=2;
    assert!(!ui.set_lines(id, 0..=3) && !ui.set_lines(id, empty));
    let mut height = |ui: &mut Ui| {
        ui.layout(&mut text, v);
        ui.bounds(id).unwrap().h
    };
    let one = height(&mut ui);
    assert!(one > 20. && one < 32.);
    ui.input(Input::Focus(id));
    ui.edit(Edit::Insert("a\nb"), false);
    let line = height(&mut ui) - one;
    assert!(line > 15. && line < 25.);
    ui.edit(Edit::Insert("\n"), false);
    assert_eq!(height(&mut ui), one + 2. * line);
    ui.edit(Edit::Insert(&"long words ".repeat(40)), false);
    assert_eq!(height(&mut ui), one + 3. * line);
    while ui.next_event().is_some() {}
    assert!(ui.key(Press::Enter).is_some());
    assert_eq!(ui.next_event(), Some(Event::Submitted(id)));
    assert!(ui.text(id).unwrap().starts_with("a\nb\nlong"));
    ui.set_text(id, "");
    assert_eq!(height(&mut ui), one);
    assert!(ui.set_submits(id, false));
    ui.key(Press::Enter);
    assert_eq!(ui.text(id), Some("\n"));
}
