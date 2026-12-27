//! Compact construction of a page or form. Everything here only calls
//! methods of [`Ui`], so built controls can be changed like all others.
use super::*;
use std::ops::RangeInclusive;

/// Adds controls to one group in reading order, see [`Ui::build`].
pub struct Builder<'a> {
    ui: &'a mut Ui,
    parent: Id,
    /// Captions stand in a column of their own.
    form: bool,
}
/// A control that was just added. Its settings can be chained.
pub struct Added<'a> {
    ui: &'a mut Ui,
    id: Id,
}

impl Ui {
    /// Fill a group. Unless it has a layout already, it becomes a column, and
    /// a page without a parent also gets padding. The result of the closure is
    /// passed on, usually the Ids that are needed later.
    ///
    /// ```
    /// use nativyra_ui::*;
    /// let mut ui = Ui::default();
    /// let page = ui.group(Rect::default());
    /// let (name, save) = ui.build(page, |b| {
    ///     b.heading("New contact");
    ///     let name = b.form(|b| {
    ///         let name = b.text_field("Name", "").id();
    ///         b.text_field("Phone", "").placeholder("+49 …");
    ///         b.password("PIN");
    ///         b.number_field("Age", 0. ..=150., 1., 30.);
    ///         b.combo_box("Group", ["Friends", "Work"], Some(0));
    ///         b.slider("Priority", 0. ..=10., 1., 5.);
    ///         b.radio_group("Call", ["Morning", "Evening"], None);
    ///         b.checkbox("Send news", false);
    ///         b.switch("Favorite", true);
    ///         name
    ///     });
    ///     (name, b.button("Save").accent().tooltip("Ctrl+S").id())
    /// });
    /// ui.layout(&mut Text::default(), Viewport::new(400, 500, 1.).unwrap());
    /// ui.input(Input::Click(save));
    /// assert_eq!(ui.next_event(), Some(Event::Activated(save)));
    /// assert_eq!(ui.text(name), Some(""));
    /// ```
    pub fn build<R>(&mut self, parent: Id, content: impl FnOnce(&mut Builder) -> R) -> R {
        if self.layout_of(parent).is_none() {
            // Inside another group, that one keeps the distance to the window.
            let page = self.path(parent).nth(1).is_none();
            let padding = Edges::all(if page { MARGIN } else { 0. });
            let layout = Layout {
                padding,
                ..Layout::column(GAP)
            };
            self.set_layout(parent, Some(layout));
        }
        content(&mut Builder {
            ui: self,
            parent,
            form: false,
        })
    }
}
const GAP: f32 = 8.;
/// Between a page and the edge of the window.
const MARGIN: f32 = 16.;
const SIZE: f32 = 14.;

impl Builder<'_> {
    pub fn ui(&mut self) -> &mut Ui {
        self.ui
    }
    /// The group that is being filled.
    pub fn parent(&self) -> Id {
        self.parent
    }
    /// Place a control that exists already.
    ///
    /// ```
    /// # use nativyra_ui::*;
    /// # let mut ui = Ui::default();
    /// # let page = ui.group(Rect::default());
    /// ui.build(page, |b| {
    ///     let logo = b.ui().label("N", 40., Align::Center);
    ///     b.add(logo).height(80.);
    /// });
    /// ```
    pub fn add(&mut self, id: Id) -> Added<'_> {
        self.place(id, false)
    }
    /// `compact` controls stay at the start instead of filling the width.
    fn place(&mut self, id: Id, compact: bool) -> Added<'_> {
        // A control made earlier still takes its place behind the others.
        self.ui.bring_to_front(id);
        self.ui.set_parent(id, Some(self.parent));
        let display = self.ui.layout_of(self.parent).map(|l| l.display);
        let form = self.form;
        let tree = matches!(self.ui.state(id), Some(widget::Widget::Tree(_)));
        self.ui.adjust(id, |l| {
            // What scrolls has no height of its own, or one that is too large.
            if (tree || l.scroll) && display == Some(Display::Row) && l.align_self.is_none() {
                l.align_self = Some(Place::Stretch);
            }
            if form {
                l.span.0 = 2;
            }
            if compact && display == Some(Display::Column) {
                l.align_self = Some(Place::Start);
            }
            if compact && display == Some(Display::Grid) {
                l.justify_self = Place::Start;
            }
        });
        Added { ui: self.ui, id }
    }
    /// Give a control its name, in a form also as a visible caption.
    fn named(&mut self, id: Id, name: &str) -> Added<'_> {
        self.ui.set_name(id, name);
        if !self.form {
            return self.place(id, false);
        }
        let caption = self.ui.label(name, SIZE, Align::Start);
        self.place(caption, false).layout(|l| {
            l.span.0 = 1;
            l.align_self = Some(Place::Center);
        });
        self.place(id, false).layout(|l| l.span.0 = 1)
    }

    /// Fill a new group with a layout of its own.
    ///
    /// ```
    /// # use nativyra_ui::*;
    /// # let mut ui = Ui::default();
    /// # let page = ui.group(Rect::default());
    /// ui.build(page, |b| {
    ///     let end = Layout { justify: Justify::End, ..Layout::row(8.) };
    ///     b.group(end, |b| {
    ///         b.button("Cancel");
    ///         b.button("OK").accent();
    ///     });
    /// });
    /// ```
    pub fn group<R>(&mut self, layout: Layout, content: impl FnOnce(&mut Builder) -> R) -> R {
        let id = self.ui.group(Rect::default());
        self.ui.set_layout(id, Some(layout));
        self.place(id, false);
        let mut inner = Builder {
            ui: self.ui,
            parent: id,
            form: false,
        };
        content(&mut inner)
    }
    pub fn row<R>(&mut self, content: impl FnOnce(&mut Builder) -> R) -> R {
        self.group(Layout::row(GAP), content)
    }
    pub fn column<R>(&mut self, content: impl FnOnce(&mut Builder) -> R) -> R {
        self.group(Layout::column(GAP), content)
    }
    /// Column that takes the free space and scrolls.
    ///
    /// ```
    /// # use nativyra_ui::*;
    /// # let mut ui = Ui::default();
    /// # let page = ui.group(Rect::default());
    /// ui.build(page, |b| {
    ///     b.scroll(|b| {
    ///         for i in 0..100 {
    ///             b.checkbox(format!("Option {i}"), false);
    ///         }
    ///     });
    ///     b.button("Close");
    /// });
    /// ```
    pub fn scroll<R>(&mut self, content: impl FnOnce(&mut Builder) -> R) -> R {
        let layout = Layout {
            scroll: true,
            grow: 1.,
            ..Layout::column(GAP)
        };
        self.group(layout, content)
    }
    /// Two columns with captions in the first one.
    pub fn form<R>(&mut self, content: impl FnOnce(&mut Builder) -> R) -> R {
        let columns = [GridTrack::Auto, GridTrack::Fraction(1.)];
        let layout = Layout {
            gap: (12., GAP),
            ..Layout::grid(columns, 0.)
        };
        self.group(layout, |b| {
            b.form = true;
            content(b)
        })
    }
    /// Empty space that pushes the following controls to the end.
    pub fn spacer(&mut self) {
        let id = self.ui.group(Rect::default());
        self.ui.set_kind(id, Kind::Plain);
        self.place(id, false).grow();
    }

    /// ```
    /// # use nativyra_ui::*;
    /// # let mut ui = Ui::default();
    /// # let page = ui.group(Rect::default());
    /// let status = ui.build(page, |b| b.label("Ready").id());
    /// ui.set_text(status, "Done");
    /// ```
    pub fn label(&mut self, text: impl Into<String>) -> Added<'_> {
        let id = self.ui.label(text, SIZE, Align::Start);
        self.place(id, false)
    }
    /// ```
    /// # use nativyra_ui::*;
    /// # let mut ui = Ui::default();
    /// # let page = ui.group(Rect::default());
    /// ui.build(page, |b| b.heading("Settings").id());
    /// ```
    pub fn heading(&mut self, text: impl Into<String>) -> Added<'_> {
        let id = self.ui.label(text, 20., Align::Start);
        self.ui.set_kind(id, Kind::Heading);
        self.place(id, false)
    }
    /// ```
    /// # use nativyra_ui::*;
    /// # let mut ui = Ui::default();
    /// # let page = ui.group(Rect::default());
    /// ui.build(page, |b| b.button("Save").accent().id());
    /// ```
    pub fn button(&mut self, text: impl Into<String>) -> Added<'_> {
        let id = self.ui.button(text, Style::Normal);
        self.ui.set_font(id, SIZE, Align::Center, true);
        self.place(id, true)
    }
    /// See [`Ui::icon_button`].
    pub fn icon_button(&mut self, icon: impl Into<Picture>, name: &str) -> Added<'_> {
        let id = self.ui.icon_button(icon, name, Style::Flat);
        self.place(id, true)
    }
    /// See [`Ui::image`].
    pub fn image(&mut self, image: impl Into<Picture>, name: &str) -> Added<'_> {
        let id = self.ui.image(image, name);
        self.place(id, true)
    }
    /// See [`Ui::link`].
    pub fn link(&mut self, text: impl Into<String>) -> Added<'_> {
        let id = self.ui.link(text);
        self.place(id, true)
    }
    /// See [`Ui::checkbox`].
    pub fn checkbox(&mut self, text: impl Into<String>, state: impl Into<Check>) -> Added<'_> {
        let id = self.ui.checkbox(text, state);
        self.place(id, true)
    }
    /// See [`Ui::switch`].
    pub fn switch(&mut self, text: impl Into<String>, on: bool) -> Added<'_> {
        let id = self.ui.switch(text, on);
        self.place(id, true)
    }
    /// A value that cannot be shown in one line starts empty.
    ///
    /// ```
    /// # use nativyra_ui::*;
    /// # let mut ui = Ui::default();
    /// # let page = ui.group(Rect::default());
    /// let mail = ui.build(page, |b| b.text_field("Mail", "a@b.c").id());
    /// assert_eq!(ui.text(mail), Some("a@b.c"));
    /// ```
    pub fn text_field(&mut self, name: &str, value: &str) -> Added<'_> {
        let input = self.ui.text_input(value).or_else(|| self.ui.text_input(""));
        let id = input.expect("an empty value is valid");
        self.ui.set_font(id, SIZE, Align::Start, true);
        self.named(id, name)
    }
    /// See [`Ui::text_area`]. An unusable value starts empty.
    pub fn text_area(&mut self, name: &str, value: &str) -> Added<'_> {
        let input = self.ui.text_area(value).or_else(|| self.ui.text_area(""));
        self.named(input.expect("an empty value is valid"), name)
    }
    /// See [`Ui::rich_text`]. An unusable text is left out.
    pub fn rich_text(&mut self, text: &str, spans: Vec<Span>) -> Added<'_> {
        let made = self.ui.rich_text(text, spans);
        let id = made.or_else(|| self.ui.rich_text("", Vec::new()));
        self.place(id.expect("an empty text is valid"), false)
    }
    /// Empty text field that shows dots.
    ///
    /// ```
    /// # use nativyra_ui::*;
    /// # let mut ui = Ui::default();
    /// # let page = ui.group(Rect::default());
    /// ui.build(page, |b| b.password("Password").id());
    /// ```
    pub fn password(&mut self, name: &str) -> Added<'_> {
        let id = self.text_field(name, "").id;
        self.ui.set_masked(id, true);
        Added { ui: self.ui, id }
    }
    /// See [`Ui::number_field`].
    ///
    /// # Panics
    /// For an empty or infinite range or without a step.
    pub fn number_field(
        &mut self,
        name: &str,
        range: RangeInclusive<f64>,
        step: f64,
        value: f64,
    ) -> Added<'_> {
        let id = self.ui.number_field(range, step, value);
        self.named(id.expect("a range with a step"), name)
    }
    /// See [`Ui::slider`].
    ///
    /// # Panics
    /// For an empty or infinite range.
    pub fn slider(
        &mut self,
        name: &str,
        range: RangeInclusive<f64>,
        step: f64,
        value: f64,
    ) -> Added<'_> {
        let id = self.ui.slider(range, step, value);
        self.named(id.expect("a range"), name)
    }
    /// See [`Ui::combo_box`].
    pub fn combo_box<T: Into<String>>(
        &mut self,
        name: &str,
        options: impl IntoIterator<Item = T>,
        selected: Option<usize>,
    ) -> Added<'_> {
        let id = self.ui.combo_box(options, selected);
        self.named(id, name)
    }
    /// See [`Ui::radio_group`].
    pub fn radio_group<T: Into<String>>(
        &mut self,
        name: &str,
        options: impl IntoIterator<Item = T>,
        selected: Option<usize>,
    ) -> Added<'_> {
        let id = self.ui.radio_group(options, selected);
        self.named(id, name)
    }
    /// See [`Ui::tab_bar`].
    pub fn tab_bar<T: Into<String>>(
        &mut self,
        titles: impl IntoIterator<Item = T>,
        selected: usize,
    ) -> Added<'_> {
        let id = self.ui.tab_bar(titles, selected);
        self.place(id, false)
    }
    /// See [`Ui::progress`].
    pub fn progress(&mut self, name: &str, part: Option<f64>) -> Added<'_> {
        let id = self.ui.progress(part);
        self.named(id, name)
            .layout(|l| l.align_self = Some(Place::Center))
    }
    /// Tree view that takes the free space, see [`Ui::tree_view`].
    pub fn tree_view(&mut self, name: &str, items: Vec<TreeItem>) -> Added<'_> {
        let id = self.ui.tree_view(24.).expect("a sensible height");
        self.ui.set_items(id, items);
        self.ui.set_name(id, name);
        // Some rows show even where nothing gives it a height.
        self.place(id, false)
            .grow()
            .layout(|l| l.min_height = Some(3. * 24.))
    }
    /// See [`Ui::splitter`].
    ///
    /// # Panics
    /// For an unknown target or a range that is no size.
    pub fn splitter(&mut self, target: Id, axis: Axis, range: RangeInclusive<f64>) -> Added<'_> {
        let id = self.ui.splitter(target, axis, range);
        let id = id.expect("a target and a range of sizes");
        self.place(id, false)
            .layout(|l| l.align_self = Some(Place::Stretch))
    }
}
impl Added<'_> {
    pub fn id(self) -> Id {
        self.id
    }
    /// Change anything about its place.
    pub fn layout(self, change: impl FnOnce(&mut Layout)) -> Self {
        self.ui.adjust(self.id, change);
        self
    }
    /// Take the free space of the row or column.
    pub fn grow(self) -> Self {
        self.layout(|l| l.grow = 1.)
    }
    pub fn width(self, width: f32) -> Self {
        self.layout(|l| l.width = Length::Px(width))
    }
    pub fn height(self, height: f32) -> Self {
        self.layout(|l| l.height = Length::Px(height))
    }
    pub fn name(self, name: impl Into<String>) -> Self {
        self.ui.set_name(self.id, name);
        self
    }
    /// See [`Ui::set_tooltip`].
    pub fn tooltip(self, text: impl Into<String>) -> Self {
        self.ui.set_tooltip(self.id, text);
        self
    }
    /// See [`Ui::set_look`].
    pub fn look(self, look: Look) -> Self {
        self.ui.set_look(self.id, look);
        self
    }
    /// Icon before the text of a button, see [`Ui::set_icon`].
    pub fn icon(self, icon: impl Into<Picture>) -> Self {
        self.ui.set_icon(self.id, Some(icon.into()), 18.);
        self
    }
    pub fn placeholder(self, text: impl Into<String>) -> Self {
        self.ui.set_placeholder(self.id, text);
        self
    }
    pub fn disabled(self) -> Self {
        self.ui.set_enabled(self.id, false);
        self
    }
    /// Highlight the most important button.
    pub fn accent(self) -> Self {
        self.ui.set_style(self.id, Style::Accent);
        self
    }
}
