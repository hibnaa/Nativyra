//! Controls made from Markdown, and which of them survive a change.
use nativyra_markdown::{Markdown, MarkdownEvent, Palette, Style};
use nativyra_ui::{Style as Button, *};

struct App {
    ui: Ui,
    text: Text,
    v: Viewport,
    md: Markdown,
}
impl App {
    fn new(source: &str) -> Self {
        let mut ui = Ui::default();
        let page = ui.group(Rect::default());
        ui.set_layout(page, Some(Layout::column(0.)));
        let style = Style::new(&ui.theme);
        let mut md = Markdown::new(&mut ui, page, style);
        md.set(&mut ui, source);
        let v = Viewport::new(500, 2000, 1.).unwrap();
        let text = Text::default();
        let mut app = Self { ui, text, v, md };
        app.layout();
        app
    }
    fn layout(&mut self) {
        self.ui.layout(&mut self.text, self.v);
    }
    fn set(&mut self, source: &str) {
        self.md.set(&mut self.ui, source);
        self.layout();
    }
    fn blocks(&self) -> Vec<Id> {
        self.ui.children(self.md.group()).collect()
    }
    /// Every text below the Markdown, from top to bottom.
    fn texts(&self) -> Vec<(String, Rect)> {
        let (mut open, mut out) = (vec![self.md.group()], Vec::new());
        while let Some(id) = open.pop() {
            let mut inner: Vec<_> = self.ui.children(id).collect();
            inner.reverse();
            open.extend(inner);
            let text = self.ui.text(id).unwrap_or_default();
            if !text.is_empty() {
                out.push((text.to_owned(), self.ui.bounds(id).unwrap()));
            }
        }
        out
    }
    fn events(&mut self) -> Vec<MarkdownEvent> {
        let mut out = Vec::new();
        while let Some(event) = self.ui.next_event() {
            out.extend(self.md.control(&mut self.ui, &event));
        }
        out
    }
}
const ALL: &str = "# Title\n\nSome *text* with a [link](https://example.com).\n\n1. one\n2. two\n   - inner `code`\n\n> quote\n\n| Name | Count |\n|:--|--:|\n| a | 1 |\n| b | 22 |\n\n---\n\n```rust\nfn main() {}\n```\n\nEnd";

#[test]
fn everything_has_a_place() {
    let a = App::new(ALL);
    let texts = a.texts();
    let at = |text: &str| texts.iter().find(|t| t.0 == text).expect(text).1;
    for (text, r) in &texts {
        let inside = r.w > 0. && r.h > 0. && r.x >= 0. && r.x + r.w <= 500.;
        assert!(inside, "{text} {r:?}");
    }
    assert!(at("Title").h > at("End").h);
    assert!(at("1.").x < at("one").x && at("1.").y == at("one").y);
    assert!(at("•").x > at("1.").x && at("•").x >= at("two").x);
    assert!(at("quote").x > at("End").x);
    // Numbers end at the same edge, and columns begin at the same one.
    let end = |r: Rect| r.x + r.w;
    assert!((end(at("1")) - end(at("22"))).abs() < 1.5);
    assert_eq!(at("a").x, at("Name").x);
    let code = at("fn main() {}");
    assert!(at("rust").y < code.y && at("Copy").y < code.y && code.y < at("End").y);
    // Blocks follow each other without overlap.
    let places = a.blocks().into_iter().map(|id| a.ui.bounds(id).unwrap());
    let places: Vec<_> = places.collect();
    assert!(
        places
            .windows(2)
            .all(|w| w[0].y + w[0].h + 10. <= w[1].y + 1.)
    );
}

#[test]
fn arriving_text_keeps_what_is_there() {
    let mut a = App::new("");
    let mut kept = Vec::new();
    let mut made = 0;
    for (end, _) in ALL.char_indices().chain([(ALL.len(), ' ')]) {
        a.set(&ALL[..end]);
        let now = a.blocks();
        let same = kept.iter().zip(&now).take_while(|(a, b)| a == b).count();
        made += now.len() - same;
        // Only the last block may be replaced.
        assert!(same + 1 >= kept.len(), "{}", &ALL[..end]);
        kept = now;
    }
    // A few blocks look like another kind at first.
    assert!(made <= 2 * kept.len() + 2, "{made} for {}", kept.len());
    let whole = App::new(ALL);
    assert_eq!(a.texts(), whole.texts());
    // A change in the middle leaves the rest alone.
    a.set(&ALL.replace("Some", "Other").replace("| 22", "| 23"));
    assert_eq!(a.blocks(), kept);
    a.set("# Title");
    assert_eq!(a.blocks(), kept[..1]);
    a.set("");
    assert!(a.blocks().is_empty());
}

#[test]
fn links_and_code_report_to_their_owner() {
    let mut a = App::new("> see [this](javascript:x)\n>\n> ```\n> a\n> b\n> ```");
    let foreign = a.ui.button("x", Button::Normal);
    a.ui.set_bounds(foreign, Rect::new(0., 900., 50., 20.));
    a.ui.input(Input::Click(foreign));
    assert!(a.events().is_empty());
    a.ui.input(Input::Focus(foreign));
    a.ui.input(Input::Tab { reverse: false });
    a.ui.key(Press::Enter);
    assert_eq!(a.events(), [MarkdownEvent::Link("javascript:x".into())]);
    a.ui.input(Input::Tab { reverse: false });
    a.ui.input(Input::Activate);
    assert_eq!(a.events(), [MarkdownEvent::Copied]);
    assert_eq!(a.ui.take_copy().as_deref(), Some("a\nb"));
}

#[test]
fn colors_follow_the_theme() {
    assert_eq!(Palette::of(&Theme::DARK), Palette::DARK);
    assert_eq!(Palette::of(&Theme::LIGHT), Palette::LIGHT);
    let mut a = App::new("text\n\n```rs\nlet x = 1;\n```");
    let before = a.texts();
    a.md.set_style(&mut a.ui, Style::new(&Theme::LIGHT));
    a.layout();
    assert_eq!(a.texts(), before);
}
