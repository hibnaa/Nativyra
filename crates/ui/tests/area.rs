//! Text on several lines: editing against a simple model, scrolling, wrapping
//! and what assistive technology gets.
use accesskit::{Action, ActionData, NodeId, Role, TextPosition, TextSelection};
use nativyra_ui::*;
use unicode_segmentation::UnicodeSegmentation;

struct App {
    ui: Ui,
    text: Text,
    v: Viewport,
    id: Id,
}
impl App {
    fn new(value: &str, w: f32, h: f32) -> Self {
        let mut ui = Ui::default();
        let id = ui.text_area(value).unwrap();
        ui.set_bounds(id, Rect::new(10., 10., w, h));
        ui.input(Input::Focus(id));
        let v = Viewport::new(700, 400, 1.).unwrap();
        let text = Text::default();
        let mut app = Self { ui, text, v, id };
        app.ui.semantics_update(v, "App");
        app.layout();
        app
    }
    fn layout(&mut self) {
        self.ui.layout(&mut self.text, self.v);
        assert!(!self.ui.layout(&mut self.text, self.v), "settled");
    }
    fn edit(&mut self, edit: Edit<'_>) -> bool {
        let done = self.ui.edit(edit, false);
        self.layout();
        done
    }
    fn value(&self) -> &str {
        self.ui.text(self.id).unwrap()
    }
    fn click(&mut self, x: f32, y: f32, clicks: u32, extend: bool) {
        self.ui.input(Input::Move(x, y));
        self.ui.input(Input::Down);
        self.ui.click_at(&mut self.text, self.v, x, clicks, extend);
        self.layout();
    }
    fn pixels(&mut self) -> Vec<u32> {
        let mut pixels = vec![0; 700 * 400];
        let scene = self.ui.scene(self.v, &mut self.text);
        scene.paint(&mut pixels, scene.bounds()).unwrap();
        pixels
    }
    /// Text and selection as an adapter reads them.
    fn told(&self) -> (String, usize, usize) {
        let update = self.ui.semantics(self.v, "App");
        let tree = accesskit_consumer::Tree::new(update, true);
        let id = NodeId(self.id.raw());
        let node = tree.state().root().children().find(|n| n.locate().0 == id);
        let node = node.unwrap();
        assert!(node.supports_text_ranges());
        let text = node.document_range().text();
        let selection = node.text_selection().unwrap();
        let place = |p: accesskit_consumer::TextPosition| p.to_global_usv_index();
        (text, place(selection.start()), place(selection.end()))
    }
}

struct Rng(u64);
impl Rng {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        ((self.0 >> 32) % n as u64) as usize
    }
}

/// Graphemes with two positions between them.
#[derive(Clone)]
struct Model {
    all: Vec<String>,
    anchor: usize,
    caret: usize,
}
impl Model {
    fn text(&self) -> String {
        self.all.concat()
    }
    fn range(&self) -> std::ops::Range<usize> {
        self.anchor.min(self.caret)..self.anchor.max(self.caret)
    }
    fn replace(&mut self, range: std::ops::Range<usize>, with: &str) {
        let with: Vec<String> = with.graphemes(true).map(Into::into).collect();
        self.caret = range.start + with.len();
        self.anchor = self.caret;
        self.all.splice(range, with);
    }
    fn go(&mut self, to: usize, extend: bool) {
        self.caret = to;
        if !extend {
            self.anchor = to;
        }
    }
    fn start(&self) -> usize {
        let before = self.all[..self.caret].iter().rposition(|g| g == "\n");
        before.map_or(0, |i| i + 1)
    }
    fn end(&self) -> usize {
        let after = self.all[self.caret..].iter().position(|g| g == "\n");
        after.map_or(self.all.len(), |i| self.caret + i)
    }
    fn line(&self, at: usize) -> usize {
        self.all[..at].iter().filter(|g| *g == "\n").count()
    }
    fn chars(&self, at: usize) -> usize {
        self.all[..at].concat().chars().count()
    }
}

#[test]
fn editing_equals_a_simple_model() {
    const PARTS: [&str; 9] = [
        "a",
        "word ",
        "\n",
        "e\u{301}",
        "👍🏽",
        "אב",
        "\n\n",
        "\t",
        "two\r\nlines",
    ];
    for seed in 1..=120u64 {
        let mut r = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        let first = "one\ntwo words\n\nfour";
        // Lines never wrap in half of the runs, so the model knows them.
        let wide = seed % 2 == 0;
        let mut a = App::new(first, if wide { 680. } else { 70. }, 60.);
        let count = first.graphemes(true).count();
        let mut m = Model {
            all: first.graphemes(true).map(Into::into).collect(),
            anchor: count,
            caret: count,
        };
        for step in 0..80 {
            let what = format!("seed {seed}, step {step}");
            let extend = r.below(3) == 0;
            let range = m.range();
            match r.below(12) {
                0..=3 => {
                    let part = PARTS[r.below(PARTS.len())];
                    a.ui.edit(Edit::Insert(part), false);
                    m.replace(range, &part.replace("\r\n", "\n"));
                }
                4 => {
                    a.ui.edit(Edit::Backspace, false);
                    let from = if range.is_empty() {
                        range.start.saturating_sub(1)
                    } else {
                        range.start
                    };
                    m.replace(from..range.end, "");
                }
                5 => {
                    a.ui.edit(Edit::Delete, false);
                    let to = if range.is_empty() {
                        (range.end + 1).min(m.all.len())
                    } else {
                        range.end
                    };
                    m.replace(range.start..to, "");
                }
                6 => {
                    a.ui.edit(Edit::Left, extend);
                    let to = if extend || range.is_empty() {
                        m.caret.saturating_sub(1)
                    } else {
                        range.start
                    };
                    m.go(to, extend);
                }
                7 => {
                    a.ui.edit(Edit::Right, extend);
                    let to = if extend || range.is_empty() {
                        (m.caret + 1).min(m.all.len())
                    } else {
                        range.end
                    };
                    m.go(to, extend);
                }
                8 => {
                    let end = r.below(2) == 0;
                    let edit = if end { Edit::TextEnd } else { Edit::TextStart };
                    a.ui.edit(edit, extend);
                    m.go(if end { m.all.len() } else { 0 }, extend);
                }
                9 if wide => {
                    let end = r.below(2) == 0;
                    a.ui.edit(if end { Edit::End } else { Edit::Home }, extend);
                    m.go(if end { m.end() } else { m.start() }, extend);
                }
                10 | 11 => {
                    let down = r.below(2) == 0;
                    let from = if extend || range.is_empty() {
                        m.caret
                    } else if down {
                        range.end
                    } else {
                        range.start
                    };
                    a.ui.edit(if down { Edit::Down } else { Edit::Up }, extend);
                    a.layout();
                    // The model has no widths. Take the column, check the line.
                    let (_, start, end) = a.told();
                    let anchor = m.chars(m.anchor);
                    let to = if extend && end != anchor { end } else { start };
                    let to = (0..=m.all.len()).find(|&i| m.chars(i) == to);
                    let to = to.unwrap_or_else(|| panic!("between graphemes, {what}"));
                    if down {
                        assert!(to >= from, "{what}");
                    } else {
                        assert!(to <= from, "{what}");
                    }
                    if wide {
                        let (line, last) = (m.line(from), m.line(m.all.len()));
                        let next = if down {
                            (line + 1).min(last)
                        } else {
                            line.saturating_sub(1)
                        };
                        assert_eq!(m.line(to), next, "{what}");
                    }
                    m.go(to, extend);
                }
                _ => {}
            }
            assert_eq!(a.value(), m.text(), "{what}");
            // Several commands may come between two layouts.
            if r.below(3) > 0 {
                a.layout();
            }
            let range = m.range();
            let expected = (m.text(), m.chars(range.start), m.chars(range.end));
            assert_eq!(a.told(), expected, "{what}");
            let selected = m.all[range].concat();
            assert_eq!(a.ui.selected_text().unwrap_or(""), selected, "{what}");
        }
        while a.edit(Edit::Undo) {}
        assert_eq!(a.value(), first, "undone, seed {seed}");
        while a.edit(Edit::Redo) {}
        assert_eq!(a.value(), m.text(), "redone, seed {seed}");
    }
}

#[test]
fn vertical_movement_keeps_the_column() {
    let mut a = App::new("a long first line\nab\nanother long line", 600., 100.);
    a.edit(Edit::TextStart);
    for _ in 0..12 {
        a.edit(Edit::Right);
    }
    a.edit(Edit::Down);
    assert_eq!(a.told().1, 20, "end of the short line");
    a.edit(Edit::Down);
    let at = a.told().1;
    assert!((30..=36).contains(&at), "back in the column, at {at}");
    a.edit(Edit::Up);
    a.edit(Edit::Up);
    assert_eq!(a.told().1, 12);
    a.edit(Edit::Up);
    assert_eq!(a.told().1, 0);
}

#[test]
fn wrapped_lines_have_their_own_ends() {
    let words = "several words that need more than one line here";
    let mut a = App::new(words, 120., 200.);
    a.edit(Edit::TextStart);
    a.edit(Edit::End);
    let end = a.told().1;
    assert!(end > 0 && end < words.len());
    a.edit(Edit::End);
    assert_eq!(a.told().1, end, "stays on its line");
    a.edit(Edit::Home);
    assert_eq!(a.told().1, 0);
    a.edit(Edit::Down);
    a.edit(Edit::Home);
    let second = a.told().1;
    assert!(second > 0 && words[..second].ends_with(' '));
}

#[test]
fn caret_stays_in_view_and_the_wheel_scrolls() {
    let lines: Vec<String> = (0..200).map(|i| format!("Line {i}")).collect();
    let mut a = App::new(&lines.join("\n"), 200., 100.);
    let area = Rect::new(10., 10., 200., 100.);
    let inside = |a: &App| {
        let r = a.ui.input_bounds().expect("the caret is visible");
        r.y >= area.y && r.y + r.h <= area.y + area.h && r.h > 10. && r.w < 5.
    };
    a.edit(Edit::TextEnd);
    assert!(inside(&a));
    a.edit(Edit::TextStart);
    assert!(inside(&a));
    for _ in 0..30 {
        a.edit(Edit::PageDown);
        assert!(inside(&a));
    }
    a.edit(Edit::TextStart);
    a.ui.input(Input::Move(50., 50.));
    let before = a.pixels();
    assert!(a.ui.wheel(300.));
    a.layout();
    assert_ne!(before, a.pixels());
    // The whole field stands in for a caret that is scrolled away.
    assert_eq!(a.ui.input_bounds(), Some(area));
    assert_eq!(a.told().1, 0);
    // Pressing a key returns to it.
    a.edit(Edit::Insert("x"));
    assert!(inside(&a));
    assert!(a.value().starts_with("xLine 0\n"));
    assert!(!a.ui.wheel(-1.), "already at the top");
}

#[test]
fn the_scroll_bar_follows_the_pointer() {
    let mut a = App::new(&"line\n".repeat(300), 200., 100.);
    a.edit(Edit::TextStart);
    let top = a.pixels();
    a.ui.input(Input::Move(205., 15.));
    a.ui.input(Input::Down);
    a.ui.input(Input::Move(205., 300.));
    a.layout();
    let bottom = a.pixels();
    assert_ne!(top, bottom);
    a.ui.input(Input::Up);
    assert_eq!(a.told().1, 0, "dragging the bar selects nothing");
    a.ui.input(Input::Move(205., 15.));
    a.layout();
    assert!(a.pixels() != top, "released");
}

#[test]
fn pointer_selects_across_lines() {
    let mut a = App::new("first line\nsecond line\nthird", 300., 100.);
    a.click(18., 18., 1, false);
    assert_eq!(a.told().1, 0);
    a.ui.input(Input::Move(500., 40.));
    a.ui.caret_at(&mut a.text, a.v, 500., true);
    assert_eq!(a.ui.selected_text(), Some("first line\nsecond line"));
    a.ui.input(Input::Up);
    a.click(25., 40., 2, false);
    assert_eq!(a.ui.selected_text(), Some("second"));
    a.ui.input(Input::Up);
    a.click(25., 40., 3, false);
    assert_eq!(a.ui.selected_text(), Some("second line"));
    a.ui.input(Input::Up);
    a.click(25., 300., 1, false);
    a.ui.input(Input::Up);
}

#[test]
fn composition_is_shown_but_not_kept() {
    let mut a = App::new("ab\ncd", 300., 100.);
    a.edit(Edit::TextStart);
    a.edit(Edit::Right);
    let before = a.pixels();
    let start = a.ui.input_bounds().unwrap();
    a.edit(Edit::Preedit("wide", None));
    assert_ne!(before, a.pixels());
    assert!(a.ui.input_bounds().unwrap().x > start.x);
    assert_eq!(a.value(), "ab\ncd");
    a.edit(Edit::Cancel);
    assert!(before == a.pixels());
    a.edit(Edit::Preedit("w", None));
    a.edit(Edit::Insert("é"));
    assert_eq!(a.value(), "aéb\ncd");
}

#[test]
fn limits_and_reading() {
    let mut ui = Ui::default();
    assert!(ui.text_area(&"x".repeat(1 << 20)).is_some());
    assert!(ui.text_area(&"x".repeat((1 << 20) + 1)).is_none());
    assert!(ui.text_area("bell\u{7}").is_none());
    let mut a = App::new("abc", 300., 100.);
    assert!(a.ui.set_max_len(a.id, 5) && !a.ui.set_max_len(a.id, (1 << 20) + 1));
    a.edit(Edit::Insert("d\ne\nf"));
    assert_eq!(a.value(), "abcd\n");
    a.ui.set_read_only(a.id, true);
    assert!(!a.edit(Edit::Insert("x")) && !a.edit(Edit::Backspace));
    a.edit(Edit::SelectAll);
    assert_eq!(a.ui.selected_text(), Some("abcd\n"));
    a.ui.key(Press::Enter);
    assert_eq!(a.value(), "abcd\n");
    a.ui.set_read_only(a.id, false);
    a.edit(Edit::TextStart);
    a.edit(Edit::Delete);
    assert!(a.ui.key(Press::Enter).is_some());
    assert_eq!(a.value(), "\nbcd\n");
    assert_eq!(a.ui.next_event(), Some(Event::Edited(a.id)));
}

#[test]
fn assistive_technology_selects_and_knows_places() {
    let mut a = App::new("abc\ndef", 300., 100.);
    let update = a.ui.semantics(a.v, "App");
    let runs: Vec<_> = update
        .nodes
        .iter()
        .filter(|(_, n)| n.role() == Role::TextRun)
        .collect();
    assert_eq!(runs.len(), 2);
    let (first, second) = (runs[0], runs[1]);
    assert_eq!(first.1.character_lengths(), [1, 1, 1, 1]);
    let positions = first.1.character_positions().unwrap();
    assert!(positions.len() == 4 && positions.is_sorted() && positions[2] > 0.);
    assert_eq!(first.1.character_widths().unwrap().len(), 4);
    let (one, two) = (first.1.bounds().unwrap(), second.1.bounds().unwrap());
    assert!(two.y0 >= one.y1 && one.x0 == 18.);
    let place = |id, character_index| TextPosition {
        node: id,
        character_index,
    };
    let selection = TextSelection {
        anchor: place(first.0, 1),
        focus: place(second.0, 2),
    };
    let data = ActionData::SetTextSelection(selection);
    let id = NodeId(a.id.raw());
    a.ui.perform(Action::SetTextSelection, id, Some(data));
    assert_eq!(a.ui.selected_text(), Some("bc\nde"));
    let node = update.nodes.iter().find(|n| n.0 == id).unwrap();
    assert_eq!(node.1.role(), Role::MultilineTextInput);
}

#[test]
fn very_long_texts_are_told_in_part() {
    let mut a = App::new(&"line\n".repeat(20_000), 300., 100.);
    for edit in [Edit::TextEnd, Edit::TextStart, Edit::PageDown] {
        a.edit(edit);
        let update = a.ui.semantics(a.v, "App");
        assert!(update.nodes.len() < 1600, "{}", update.nodes.len());
        accesskit_consumer::Tree::new(update, true);
    }
}

#[test]
fn lines_of_both_directions_start_on_the_right_when_mirrored() {
    let lines = [
        "left to right",
        "שלום עולם",
        "12 שלום",
        "",
        "שלום שלום שלום שלום שלום שלום שלום שלום שלום שלום",
    ];
    let mut a = App::new(&lines.join("\n"), 200., 300.);
    a.ui.set_direction(Direction::RightToLeft);
    a.layout();
    // The bar is on the left, so the text ends 8 pixels before the border.
    let edge = 202.;
    for (line, words) in lines.iter().enumerate() {
        a.edit(Edit::TextStart);
        for _ in 0..line {
            a.edit(Edit::Down);
        }
        // Positions of the caret from the start to the end of the line.
        let mut seen = Vec::new();
        a.edit(Edit::Home);
        for _ in 0..=words.chars().count() {
            let r = a.ui.input_bounds().unwrap();
            assert!(r.w < 5., "caret of line {line} is visible, {r:?}");
            seen.push(r.x);
            a.edit(Edit::Right);
        }
        let right = seen.iter().copied().fold(0., f32::max);
        // Before digits the caret is one of them away from the edge.
        assert!(
            (edge - 10.0..=edge).contains(&right),
            "line {line}: {right}"
        );
        let r = a.ui.bounds(a.id).unwrap();
        assert!(seen.iter().all(|&x| x > r.x + 12.));
    }
}

/// Run with `--ignored --nocapture` in release mode.
#[test]
#[ignore = "measures time"]
fn benchmark() {
    for lines in [100, 2_000, 23_000] {
        let line = "Some words that make a line of usual length.\n";
        let mut a = App::new(&line.repeat(lines), 400., 300.);
        a.edit(Edit::TextStart);
        for told in [false, true] {
            let mut run = |name: &str, edits: fn() -> [Edit<'static>; 2]| {
                let start = std::time::Instant::now();
                for edit in (0..10).flat_map(|_| edits()) {
                    a.ui.edit(edit, false);
                    a.ui.layout(&mut a.text, a.v);
                    a.ui.scene(a.v, &mut a.text);
                    if told {
                        a.ui.semantics_update(a.v, "App");
                    }
                }
                let each = start.elapsed() / 20;
                println!("{lines} lines, {name}, told {told}: {each:?}");
            };
            run("move", || [Edit::Down, Edit::Up]);
            run("type", || [Edit::Insert("x"), Edit::Backspace]);
        }
    }
}

#[test]
fn rich_text_wraps_shows_styles_and_is_read_only() {
    let mut ui = Ui::default();
    let page = ui.group(Rect::default());
    let words = "Some words of which a few are bold and others are blue.";
    let blue = Span {
        paint: Some(Paint(Ink::Rgb(0x0000ff), 255)),
        ..Span::new(5..10)
    };
    let id = ui.build(page, |b| b.rich_text(words, vec![blue.clone()]).id());
    let mut text = Text::default();
    let mut height = |ui: &mut Ui, w| {
        let v = Viewport::new(w, 400, 1.).unwrap();
        ui.layout(&mut text, v);
        let mut pixels = vec![0u32; (w * 400) as usize];
        let scene = ui.scene(v, &mut text);
        scene.paint(&mut pixels, scene.bounds()).unwrap();
        let strong = |p: &&u32| **p & 0xff > 200 && **p & 0xffff00 < 0x404000;
        (
            ui.bounds(id).unwrap().h,
            pixels.iter().filter(strong).count(),
        )
    };
    let (wide, seen) = height(&mut ui, 700);
    let (narrow, _) = height(&mut ui, 160);
    assert!(narrow >= wide * 3. - 1., "{narrow} {wide}");
    assert!(seen > 10, "{seen} blue pixels");
    assert!(ui.set_spans(id, vec![]) && !ui.set_spans(id, vec![]));
    assert_eq!(height(&mut ui, 700).1, 0);
    // Not a tab stop, but a press focuses it for copying.
    ui.input(Input::Tab { reverse: false });
    assert_eq!(ui.focused(), None);
    let r = ui.bounds(id).unwrap();
    ui.input(Input::Move(r.x + 5., r.y + 5.));
    ui.input(Input::Down);
    assert_eq!(ui.editing(), Some(id));
    ui.edit(Edit::SelectAll, false);
    assert_eq!(ui.selected_text(), Some(words));
    assert!(!ui.edit(Edit::Insert("x"), false));
    let update = ui.semantics(Viewport::new(700, 400, 1.).unwrap(), "App");
    let node = update.nodes.iter().find(|n| n.0.0 == id.raw()).unwrap();
    assert_eq!(node.1.role(), Role::Document);
    // Spans outside of the text do no harm.
    let backwards = std::ops::Range { start: 7, end: 3 };
    assert!(ui.set_spans(id, vec![Span::new(50..900), Span::new(backwards)]));
    height(&mut ui, 300);
}
