//! Controls with a value of their own. They change it themselves and report
//! that as an [`Event`]. Each is an ordinary control, so bounds, layouts,
//! names, tokens and enabling work as usual.
use super::{outline::Outline, *};
use accesskit::{Action, HasPopup, Node, Orientation, Role, Toggled};
use nativyra_layout::Axis;
use std::ops::RangeInclusive;

/// A key without a meaning of its own for text input, see [`Ui::key`]. Arrows
/// are physical directions.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Press {
    Up,
    Down,
    Left,
    Right,
    Home,
    End,
    PageUp,
    PageDown,
    Enter,
    Escape,
    /// Edits the current cell of a [`Table`].
    F2,
    /// A letter without modifier keys except Shift.
    Char(char),
}

/// Keys held down during other input.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Modifiers {
    pub shift: bool,
    /// Command on macOS, Control elsewhere.
    pub command: bool,
    pub alt: bool,
}

pub(super) enum Widget {
    Check(Check),
    Switch(bool),
    /// Tab or radio button. Its group knows which one is selected.
    Item {
        tab: bool,
    },
    Choices {
        /// Not its index, which changes with the other items.
        selected: Option<Id>,
        tabs: bool,
    },
    Slider(Span),
    Number {
        span: Span,
        decimals: usize,
    },
    Combo {
        options: Vec<String>,
        selected: Option<usize>,
    },
    Link,
    Picture {
        image: Picture,
        fit: Fit,
        tint: Option<Paint>,
    },
    /// Unknown with None.
    Progress(Option<f64>),
    Splitter {
        span: Span,
        target: Id,
        axis: Axis,
        /// Pointer and size when dragging began.
        grab: Option<(f32, f64)>,
    },
    Tree(Box<Outline>),
    /// Rows of a table that takes the focus for them.
    Rows {
        current: Option<Id>,
        multiple: bool,
    },
    /// Row of a tree.
    Branch {
        level: usize,
        position: usize,
        siblings: usize,
        open: Option<bool>,
        selected: bool,
    },
}
/// A number within limits.
#[derive(Clone, Copy)]
pub(super) struct Span {
    min: f64,
    max: f64,
    /// Zero for any value.
    step: f64,
    pub value: f64,
}
impl Span {
    fn new(range: RangeInclusive<f64>, step: f64, value: f64) -> Option<Self> {
        let (min, max) = range.into_inner();
        let mut span = Self {
            min,
            max,
            step,
            value,
        };
        let fine = min.is_finite() && max.is_finite() && min < max && (max - min).is_finite();
        (fine && step.is_finite() && step >= 0. && value.is_finite()).then(|| {
            span.value = span.fit(value);
            span
        })
    }
    /// Nearest allowed value.
    fn fit(&self, value: f64) -> f64 {
        let value = value.clamp(self.min, self.max);
        if self.step == 0. {
            return value;
        }
        let steps = ((value - self.min) / self.step).round();
        let value = self.min + steps * self.step;
        // The last step may not reach the end, which can be chosen anyway.
        value.min(self.max)
    }
    fn stride(&self) -> f64 {
        if self.step > 0. {
            self.step
        } else {
            (self.max - self.min) / 100.
        }
    }
    pub fn fraction(&self) -> f64 {
        (self.value - self.min) / (self.max - self.min)
    }
}
pub(super) const TEXT: f32 = 14.;
/// Buttons at the end of a number field.
pub(super) const STEPPER: f32 = 20.;
/// Half the size of a slider's knob, which stays inside the control.
pub(super) const KNOB: f32 = 8.;

/// Digits behind the decimal point that a step needs.
fn decimals(step: f64) -> usize {
    (0..=9)
        .find(|&n| {
            let scaled = step * 10f64.powi(n);
            (scaled - scaled.round()).abs() < 1e-6
        })
        .unwrap_or(9) as usize
}

impl Ui {
    fn widget(&mut self, text: String, widget: Widget) -> Id {
        let slot = self.insert(text, TEXT, Align::Start);
        let c = self.controls.content_mut(slot);
        c.button = Some(Style::Normal);
        c.widget = Some(Box::new(widget));
        self.controls.node_mut(slot).target = true;
        self.id(slot)
    }
    pub(super) fn state(&self, id: Id) -> Option<&Widget> {
        let c = self.controls.content(self.slot(id)?);
        c.widget.as_deref()
    }
    pub(super) fn state_mut(&mut self, id: Id) -> Option<&mut Widget> {
        self.control_mut(id)?.widget.as_deref_mut()
    }

    /// Reports [`Event::Toggled`].
    ///
    /// ```
    /// # use nativyra_ui::*;
    /// # let mut ui = Ui::default();
    /// let all = ui.checkbox("Select all", Check::Mixed);
    /// ui.set_check(all, true);
    /// assert_eq!(ui.check(all), Some(Check::On));
    /// ```
    pub fn checkbox(&mut self, text: impl Into<String>, state: impl Into<Check>) -> Id {
        self.widget(text.into(), Widget::Check(state.into()))
    }
    /// For a setting that takes effect at once. Reports [`Event::Toggled`].
    ///
    /// ```
    /// # use nativyra_ui::*;
    /// # let mut ui = Ui::default();
    /// let wifi = ui.switch("Wi-Fi", true);
    /// assert_eq!(ui.check(wifi), Some(Check::On));
    /// ```
    pub fn switch(&mut self, text: impl Into<String>, on: bool) -> Id {
        self.widget(text.into(), Widget::Switch(on))
    }
    /// State of a check box or switch.
    pub fn check(&self, id: Id) -> Option<Check> {
        match self.state(id)? {
            Widget::Check(state) => Some(*state),
            Widget::Switch(on) => Some((*on).into()),
            _ => None,
        }
    }
    /// Returns false when nothing changed. A switch is off when mixed.
    pub fn set_check(&mut self, id: Id, state: impl Into<Check>) -> bool {
        let state = state.into();
        let changed = match self.state_mut(id) {
            Some(Widget::Check(old)) => std::mem::replace(old, state) != state,
            Some(Widget::Switch(old)) => {
                let on = state == Check::On;
                std::mem::replace(old, on) != on
            }
            _ => false,
        };
        if changed {
            self.changed(id);
        }
        changed
    }

    /// Exclusive options below each other. Arrow keys move the selection,
    /// which is reported as [`Event::Selected`]. The group brings a layout for
    /// its options. To place it by hand, put it into a [`group`](Self::group)
    /// with bounds.
    ///
    /// ```
    /// # use nativyra_ui::*;
    /// # let mut ui = Ui::default();
    /// let size = ui.radio_group(["Small", "Medium", "Large"], Some(1));
    /// ui.set_name(size, "Size");
    /// assert_eq!(ui.selected(size), Some(1));
    /// ```
    pub fn radio_group<T: Into<String>>(
        &mut self,
        options: impl IntoIterator<Item = T>,
        selected: Option<usize>,
    ) -> Id {
        self.choices(options, selected, false)
    }
    /// Tabs beside each other. Reports [`Event::Selected`]. Show the content
    /// that belongs to a tab with [`set_hidden`](Self::set_hidden).
    ///
    /// ```
    /// # use nativyra_ui::*;
    /// # let mut ui = Ui::default();
    /// let tabs = ui.tab_bar(["General", "Network"], 0);
    /// assert!(ui.select(tabs, Some(1)));
    /// ```
    pub fn tab_bar<T: Into<String>>(
        &mut self,
        titles: impl IntoIterator<Item = T>,
        selected: usize,
    ) -> Id {
        self.choices(titles, Some(selected), true)
    }
    fn choices<T: Into<String>>(
        &mut self,
        items: impl IntoIterator<Item = T>,
        selected: Option<usize>,
        tabs: bool,
    ) -> Id {
        let group = self.group(Rect::default());
        self.set_layout(
            group,
            Some(if tabs {
                Layout::row(2.)
            } else {
                Layout::column(0.)
            }),
        );
        for item in items {
            let id = self.widget(item.into(), Widget::Item { tab: tabs });
            self.set_parent(id, Some(group));
            self.set_layout(id, Some(Layout::default()));
        }
        if let Some(c) = self.control_mut(group) {
            c.widget = Some(Box::new(Widget::Choices {
                selected: None,
                tabs,
            }));
        }
        self.select(group, selected);
        self.rove(group);
        group
    }
    /// Items of a radio group or tab bar, without anything put beside them.
    fn items(&self, group: Id) -> Vec<Id> {
        let item = |id: &Id| matches!(self.state(*id), Some(Widget::Item { .. }));
        self.children(group).filter(item).collect()
    }
    /// The children of a control changed.
    pub(super) fn recount(&mut self, slot: Slot) {
        let c = self.controls.content(slot);
        if matches!(c.widget.as_deref(), Some(Widget::Choices { .. })) {
            self.rove(self.id(slot));
        }
    }
    /// Tab stops at the selected item, or at the first without a selection.
    fn rove(&mut self, group: Id) {
        let items = self.items(group);
        // A disabled one would keep the keyboard out of the whole group.
        let usable = |&i: &usize| {
            let slot = items.get(i).and_then(|&id| self.slot(id));
            slot.is_some_and(|s| self.controls.node(s).enabled)
        };
        let selected = self.selected(group).filter(usable);
        let stop = selected.or_else(|| (0..items.len()).find(usable));
        for (i, &id) in items.iter().enumerate() {
            self.set_tab_stop(id, Some(i) == stop);
            self.set_position_in_set(id, i);
        }
        self.set_size_of_set(group, items.len());
    }

    /// Text field with a list of options to choose from. Typing goes to the
    /// option that starts with the letters. Reports [`Event::Selected`].
    ///
    /// ```
    /// # use nativyra_ui::*;
    /// # let mut ui = Ui::default();
    /// let color = ui.combo_box(["Red", "Green"], None);
    /// ui.set_name(color, "Color");
    /// ui.set_placeholder(color, "Choose a color");
    /// ui.select(color, Some(1));
    /// assert_eq!(ui.text(color), Some("Green"));
    /// ```
    pub fn combo_box<T: Into<String>>(
        &mut self,
        options: impl IntoIterator<Item = T>,
        selected: Option<usize>,
    ) -> Id {
        let options = options.into_iter().map(T::into).collect();
        let id = self.widget(
            String::new(),
            Widget::Combo {
                options,
                selected: None,
            },
        );
        self.select(id, selected);
        id
    }
    /// Replace the options of a combo box, without a selection.
    pub fn set_options<T: Into<String>>(
        &mut self,
        id: Id,
        new: impl IntoIterator<Item = T>,
    ) -> bool {
        self.select(id, None);
        let Some(Widget::Combo { options, .. }) = self.state_mut(id) else {
            return false;
        };
        *options = new.into_iter().map(T::into).collect();
        if self.is_expanded(id) {
            self.close_popups();
        }
        true
    }
    /// Selected item of a radio group, tab bar, combo box or tree.
    pub fn selected(&self, id: Id) -> Option<usize> {
        match self.state(id)? {
            Widget::Choices { selected, .. } => {
                let selected = (*selected)?;
                self.items(id).iter().position(|&item| item == selected)
            }
            Widget::Combo { selected, .. } => *selected,
            Widget::Tree(tree) => tree.selected(),
            _ => None,
        }
    }
    /// Returns false when nothing changed or there is no such item.
    pub fn select(&mut self, id: Id, index: Option<usize>) -> bool {
        let count = match self.state(id) {
            Some(Widget::Choices { .. }) => self.items(id).len(),
            Some(Widget::Combo { options, .. }) => options.len(),
            Some(Widget::Tree(_)) => return self.select_branch(id, index),
            _ => return false,
        };
        if index.is_some_and(|i| i >= count) || self.selected(id) == index {
            return false;
        }
        let mut text = None;
        let item = index.and_then(|i| self.items(id).get(i).copied());
        match self.state_mut(id) {
            Some(Widget::Choices { selected, .. }) => *selected = item,
            Some(Widget::Combo { selected, options }) => {
                *selected = index;
                text = Some(index.map_or(String::new(), |i| options[i].clone()));
            }
            _ => {}
        }
        match text {
            Some(text) => {
                self.set_text(id, &text);
            }
            None => {
                self.rove(id);
                for item in self.items(id) {
                    self.changed(item);
                }
            }
        }
        self.changed(id);
        true
    }
    /// A choice of the user.
    pub(super) fn pick(&mut self, id: Id, index: usize) -> bool {
        let new = self.select(id, Some(index));
        if new {
            self.events.push(Event::Selected { id, index });
        }
        new
    }

    /// Reports [`Event::Changed`]. A `step` of zero allows every value. None
    /// for an empty or infinite range.
    ///
    /// ```
    /// # use nativyra_ui::*;
    /// # let mut ui = Ui::default();
    /// let volume = ui.slider(0. ..=100., 5., 42.).unwrap();
    /// ui.set_name(volume, "Volume");
    /// assert_eq!(ui.value(volume), Some(40.));
    /// ```
    pub fn slider(&mut self, range: RangeInclusive<f64>, step: f64, value: f64) -> Option<Id> {
        let span = Span::new(range, step, value)?;
        Some(self.widget(String::new(), Widget::Slider(span)))
    }
    /// Text field for a number with buttons and arrow keys that change it by
    /// one step. Typed numbers count when the user leaves the field or presses
    /// Enter, are kept inside the range and rounded to the decimals of `step`.
    /// Reports [`Event::Changed`]. None for an empty or infinite range or
    /// without a step.
    ///
    /// ```
    /// # use nativyra_ui::*;
    /// # let mut ui = Ui::default();
    /// let price = ui.number_field(0. ..=999., 0.25, 9.5).unwrap();
    /// ui.set_name(price, "Price");
    /// assert_eq!(ui.text(price), Some("9.50"));
    /// ```
    pub fn number_field(
        &mut self,
        range: RangeInclusive<f64>,
        step: f64,
        value: f64,
    ) -> Option<Id> {
        let mut span = Span::new(range, step, value).filter(|s| s.step > 0.)?;
        let decimals = decimals(step);
        span.value = round(value.clamp(span.min, span.max), decimals);
        let text = self.format_number(span.value, decimals);
        let id = self.text_input(&text)?;
        self.set_font(id, TEXT, Align::Start, true);
        let c = self.control_mut(id)?;
        c.widget = Some(Box::new(Widget::Number { span, decimals }));
        Some(id)
    }
    /// Part of a task that is done, from zero to one, or None for unknown.
    ///
    /// ```
    /// # use nativyra_ui::*;
    /// # let mut ui = Ui::default();
    /// let copying = ui.progress(None);
    /// ui.set_name(copying, "Copying");
    /// ui.set_progress(copying, Some(0.3));
    /// ```
    pub fn progress(&mut self, part: Option<f64>) -> Id {
        let id = self.label("", TEXT, Align::Start);
        if let Some(c) = self.control_mut(id) {
            c.widget = Some(Box::new(Widget::Progress(None)));
        }
        self.set_progress(id, part);
        id
    }
    pub fn set_progress(&mut self, id: Id, part: Option<f64>) -> bool {
        let part = part.filter(|p| p.is_finite()).map(|p| p.clamp(0., 1.));
        let Some(Widget::Progress(old)) = self.state_mut(id) else {
            return false;
        };
        if std::mem::replace(old, part) == part {
            return false;
        }
        self.changed(id);
        true
    }
    /// Text that leads somewhere. Reports [`Event::Activated`].
    ///
    /// ```
    /// # use nativyra_ui::*;
    /// # let mut ui = Ui::default();
    /// let help = ui.link("Learn more");
    /// # ui.set_bounds(help, Rect::new(0., 0., 80., 20.));
    /// ui.input(Input::Click(help));
    /// assert_eq!(ui.next_event(), Some(Event::Activated(help)));
    /// ```
    pub fn link(&mut self, text: impl Into<String>) -> Id {
        self.widget(text.into(), Widget::Link)
    }
    /// Handle that changes the width of `target` when it moves horizontally or
    /// its height when vertically, within a range of logical pixels. Place it
    /// beside the target with a layout. Reports [`Event::Changed`] with the
    /// new size.
    ///
    /// ```
    /// # use nativyra_ui::*;
    /// # let mut ui = Ui::default();
    /// let window = ui.group(Rect::default());
    /// ui.build(window, |b| {
    ///     b.row(|b| {
    ///         let side = b.label("Files").width(200.).id();
    ///         b.splitter(side, Axis::Horizontal, 100. ..=400.);
    ///         b.label("Content").grow();
    ///     });
    /// });
    /// ```
    pub fn splitter(&mut self, target: Id, axis: Axis, range: RangeInclusive<f64>) -> Option<Id> {
        let value = *range.start();
        let span = Span::new(range, 1., value).filter(|s| s.min >= 0.)?;
        self.slot(target)?;
        let id = self.widget(
            String::new(),
            Widget::Splitter {
                span,
                target,
                axis,
                grab: None,
            },
        );
        self.splitters.push(id);
        Some(id)
    }
    /// Notice targets that changed their size for any reason, because it is
    /// the value of the splitter for assistive technology.
    pub(super) fn follow_targets(&mut self) {
        if self.splitters.is_empty() {
            return;
        }
        for id in std::mem::take(&mut self.splitters) {
            let Some(slot) = self.slot(id) else { continue };
            self.splitters.push(id);
            let size = self.value(id);
            if let Some(Widget::Splitter { span, .. }) = self.state_mut(id) {
                let size = size.unwrap_or(span.min);
                if std::mem::replace(&mut span.value, size) != size {
                    self.touch(slot, Stale::Own);
                }
            }
        }
    }
    /// Direction in which the splitter under the pointer moves, for the shape
    /// of the pointer.
    pub fn resizing(&self) -> Option<Axis> {
        let id = self.pressed.or(self.hover)?;
        if self.control(id).kind == Some(Kind::Separator) {
            // Between the columns of a table.
            return Some(Axis::Horizontal);
        }
        match self.state(id)? {
            Widget::Splitter { axis, .. } => Some(*axis),
            _ => None,
        }
    }

    /// Value of a slider or number field, size at a splitter or part of a
    /// known progress.
    pub fn value(&self, id: Id) -> Option<f64> {
        match self.state(id)? {
            Widget::Slider(span) | Widget::Number { span, .. } => Some(span.value),
            Widget::Splitter { target, axis, .. } => self.length(*target, *axis),
            Widget::Progress(part) => *part,
            _ => None,
        }
    }
    /// Change a slider, number field or splitter, inside its range. Returns
    /// false when nothing changed.
    pub fn set_value(&mut self, id: Id, value: f64) -> bool {
        if !value.is_finite() {
            return false;
        }
        let old = self.value(id);
        if old.is_none() {
            // Not even a splitter whose target was removed.
            return false;
        }
        let (new, decimals) = match self.state(id) {
            Some(Widget::Slider(span) | Widget::Splitter { span, .. }) => (span.fit(value), None),
            Some(Widget::Number { span, decimals }) => {
                let value = round(value.clamp(span.min, span.max), *decimals);
                (value, Some(*decimals))
            }
            _ => return false,
        };
        if let Some(decimals) = decimals {
            // Also when only the text is out of date.
            let text = self.format_number(new, decimals);
            self.set_text(id, &text);
        }
        if old == Some(new) {
            return false;
        }
        let mut resize = None;
        match self.state_mut(id) {
            Some(Widget::Slider(span) | Widget::Number { span, .. }) => span.value = new,
            Some(Widget::Splitter { target, axis, .. }) => resize = Some((*target, *axis)),
            _ => {}
        }
        if let Some((target, axis)) = resize {
            self.adjust(target, |l| {
                let size = Length::Px(new as f32);
                if axis == Axis::Horizontal {
                    l.width = size;
                } else {
                    l.height = size;
                }
                (l.grow, l.basis) = (0., Length::Auto);
            });
        }
        self.changed(id);
        true
    }
    fn length(&self, target: Id, axis: Axis) -> Option<f64> {
        let layout = self.layout_of(target);
        let r = self.bounds(target)?;
        let (length, size) = if axis == Axis::Horizontal {
            (layout.map(|l| l.width), r.w)
        } else {
            (layout.map(|l| l.height), r.h)
        };
        Some(match length {
            Some(Length::Px(v)) => v.into(),
            _ => size.into(),
        })
    }
    /// A change by the user.
    fn change(&mut self, id: Id, value: f64) -> bool {
        let new = !self.locked(id) && self.set_value(id, value);
        if new && let Some(value) = self.value(id) {
            self.events.push(Event::Changed { id, value });
        }
        new
    }
    /// Whether this is a number field that only the application changes.
    fn locked(&self, id: Id) -> bool {
        let c = self.slot(id).map(|s| self.controls.content(s));
        c.and_then(|c| c.editor.as_ref())
            .is_some_and(|e| e.read_only)
    }
    fn change_by(&mut self, id: Id, steps: f64) -> bool {
        self.commit_number(id);
        let (Some(old), Some(span)) = (self.value(id), self.span(id)) else {
            return false;
        };
        let resizing = matches!(self.state(id), Some(Widget::Splitter { .. }));
        let stride = if resizing { 10. } else { span.stride() };
        self.change(id, old + steps * stride)
    }
    fn span(&self, id: Id) -> Option<Span> {
        match self.state(id)? {
            Widget::Slider(s) | Widget::Number { span: s, .. } => Some(*s),
            Widget::Splitter { span, .. } => Some(*span),
            _ => None,
        }
    }

    fn format_number(&self, value: f64, decimals: usize) -> String {
        // No negative zero.
        let text = format!("{:.decimals$}", value + 0.);
        if self.strings.decimal == '.' {
            text
        } else {
            text.replace('.', self.strings.decimal.encode_utf8(&mut [0; 4]))
        }
    }
    /// Take over what was typed into a number field. Text that is no number
    /// goes back to the last one. Returns whether anything changed.
    pub(super) fn commit_number(&mut self, id: Id) -> bool {
        let Some(&Widget::Number { span, decimals }) = self.state(id) else {
            return false;
        };
        let shown = self.format_number(span.value, decimals);
        let text = self.text(id).unwrap_or_default();
        if text == shown {
            return false;
        }
        let plain = text.trim().replace(self.strings.decimal, ".");
        match plain.parse::<f64>().ok().filter(|v| v.is_finite()) {
            Some(value) => {
                self.change(id, value);
            }
            None => {
                self.set_text(id, &shown);
            }
        }
        true
    }
    pub(super) fn rewrite_numbers(&mut self) {
        let mut at = self.controls.node(ROOT).after;
        while at != ROOT {
            let node = self.controls.node(at);
            let id = node.id;
            at = node.after;
            if let Some(&Widget::Number { span, decimals }) = self.state(id) {
                let text = self.format_number(span.value, decimals);
                self.set_text(id, &text);
            }
        }
    }

    /// Let a control react to its activation. False for those that only
    /// report it.
    pub(super) fn operate(&mut self, id: Id, pointer: bool) -> bool {
        match self.state(id) {
            None | Some(Widget::Link) => return false,
            Some(Widget::Check(_) | Widget::Switch(_)) => {
                let state = Check::from(self.check(id) != Some(Check::On));
                self.set_check(id, state);
                self.events.push(Event::Toggled { id, state });
            }
            Some(Widget::Item { .. }) => {
                if let Some((group, index)) = self.choice(id) {
                    self.pick(group, index);
                    // Only now it is a tab stop that can keep the focus.
                    self.move_focus(id);
                }
            }
            Some(Widget::Combo { options, selected }) => {
                if self.is_expanded(id) {
                    self.close_popups();
                    return true;
                }
                let items = options.iter().map(MenuItem::new).collect();
                let selected = Some(*selected);
                let r = self.bounds(id).unwrap_or_default();
                self.open_list(id, r, r.w, items, selected);
            }
            Some(Widget::Branch { .. }) => self.press_branch(id, pointer),
            Some(_) => {}
        }
        true
    }
    /// Group and index of a tab or radio button.
    fn choice(&self, id: Id) -> Option<(Id, usize)> {
        let group = self.path(id).nth(1)?;
        Some((group, self.items(group).iter().position(|&c| c == id)?))
    }
    pub(super) fn is_chosen(&self, item: Id) -> bool {
        let group = self.path(item).nth(1).and_then(|g| self.state(g));
        matches!(group, Some(Widget::Choices { selected, .. }) if *selected == Some(item))
    }
    fn move_focus(&mut self, id: Id) {
        if self.focus != Some(id) {
            for id in [self.focus, Some(id)].into_iter().flatten() {
                self.mark(id);
            }
            self.focus = Some(id);
        }
    }

    /// For hosts: a key that no text field used. None when it means nothing to
    /// the control with the focus or an open menu or dialog, so that the
    /// application gets it. Tab and Space are [`Input`]s.
    pub fn key(&mut self, key: Press) -> Option<Response> {
        let hidden = self.hide_tip();
        let used = Some(Response {
            changed: true,
            ..Default::default()
        });
        if self.popup_key(key) {
            self.aim();
            return used;
        }
        if let Some(id) = self.focus.filter(|&id| self.interactive(id))
            && self.widget_key(id, key)
        {
            if !std::mem::replace(&mut self.keyboard, true)
                && let Some(id) = self.focus
            {
                self.mark(id);
            }
            if let Some(id) = self.focus {
                self.reveal(id);
            }
            return used;
        }
        // Escape first gets rid of a tooltip.
        if hidden && key == Press::Escape {
            return used;
        }
        self.dialog_key(key)
    }
    fn widget_key(&mut self, id: Id, key: Press) -> bool {
        let (ahead, back) = if self.mirrored() {
            (Press::Left, Press::Right)
        } else {
            (Press::Right, Press::Left)
        };
        // Along the reading direction.
        let across = match key {
            key if key == ahead => Some(1.),
            key if key == back => Some(-1.),
            _ => None,
        };
        if key == Press::Enter && (self.submit() || self.follow_selected(id)) {
            return true;
        }
        if self.is_text_area(id) {
            let command = match key {
                Press::Up => Edit::Up,
                Press::Down => Edit::Down,
                Press::PageUp => Edit::PageUp,
                Press::PageDown => Edit::PageDown,
                Press::Enter if !self.locked(id) => Edit::Insert("\n"),
                _ => return false,
            };
            self.edit(command, false);
            return true;
        }
        match self.state(id) {
            Some(Widget::Item { .. }) => {
                let Some((group, index)) = self.choice(id) else {
                    return false;
                };
                let tabs = matches!(self.state(group), Some(Widget::Choices { tabs: true, .. }));
                let items = self.items(group);
                let count = items.len();
                // Where to look first, and in which direction from there.
                let (first, forward) = match key {
                    Press::Down if !tabs => (index + 1, true),
                    Press::Up if !tabs => (index + count - 1, false),
                    Press::Home => (0, true),
                    Press::End => (count - 1, false),
                    _ => match across {
                        Some(a) if a > 0. => (index + 1, true),
                        Some(_) => (index + count - 1, false),
                        None => return false,
                    },
                };
                let next = (0..count)
                    .map(|n| (first + if forward { n } else { count - n }) % count)
                    .find(|&i| self.interactive(items[i]));
                if let Some(next) = next {
                    self.pick(group, next);
                    self.move_focus(items[next]);
                }
            }
            Some(Widget::Slider(span)) => {
                let span = *span;
                match key {
                    Press::Up => self.change_by(id, 1.),
                    Press::Down => self.change_by(id, -1.),
                    Press::PageUp => self.change_by(id, 10.),
                    Press::PageDown => self.change_by(id, -10.),
                    Press::Home => self.change(id, span.min),
                    Press::End => self.change(id, span.max),
                    _ => match across {
                        Some(steps) => self.change_by(id, steps),
                        None => return false,
                    },
                };
            }
            Some(Widget::Number { .. }) if self.locked(id) => return false,
            Some(Widget::Number { .. }) => {
                let steps = match key {
                    Press::Up => 1.,
                    Press::Down => -1.,
                    Press::PageUp => 10.,
                    Press::PageDown => -10.,
                    Press::Enter => return self.commit_number(id),
                    _ => return false,
                };
                self.change_by(id, steps);
            }
            Some(&Widget::Splitter {
                span, target, axis, ..
            }) => {
                let along = match (axis, key) {
                    (Axis::Vertical, Press::Down) => 1.,
                    (Axis::Vertical, Press::Up) => -1.,
                    (_, Press::Home) => {
                        self.change(id, span.min);
                        return true;
                    }
                    (_, Press::End) => {
                        self.change(id, span.max);
                        return true;
                    }
                    (Axis::Horizontal, _) if across.is_some() => across.unwrap_or(0.),
                    _ => return false,
                };
                let sign = self.split_sign(id, target, axis);
                // Reading direction and window direction agree here.
                let mirrored = self.mirrored() && axis == Axis::Horizontal;
                let sign = if mirrored { -sign } else { sign };
                self.change_by(id, along * f64::from(sign));
            }
            Some(Widget::Combo { options, selected }) => {
                let (count, selected) = (options.len(), *selected);
                if count == 0 {
                    return false;
                }
                let next = match key {
                    Press::Down => selected.map_or(0, |i| (i + 1).min(count - 1)),
                    Press::Up => selected.map_or(count - 1, |i| i.saturating_sub(1)),
                    Press::Home => 0,
                    Press::End => count - 1,
                    Press::Char(c) => {
                        let found = self.type_ahead(c, selected, count, |ui, i| {
                            match ui.control(id).widget.as_deref() {
                                Some(Widget::Combo { options, .. }) => &options[i],
                                _ => "",
                            }
                        });
                        match found {
                            Some(i) => i,
                            None => return true,
                        }
                    }
                    _ => return false,
                };
                self.pick(id, next);
            }
            Some(Widget::Tree(_)) => return self.tree_key(id, key, across),
            _ => return false,
        }
        true
    }

    /// Whether a press on this control begins to drag its value.
    pub(super) fn drag(&mut self, id: Id, start: bool) -> bool {
        let Some((x, y)) = self.pointer else {
            return false;
        };
        if let Some(moved) = self.drag_area(id, start) {
            return moved;
        }
        let r = self.bounds(id).unwrap_or_default();
        match self.state(id) {
            Some(Widget::Slider(span)) => {
                let span = *span;
                let way = f64::from((r.w - 2. * KNOB).max(1.));
                let mut part = f64::from(x - r.x - KNOB) / way;
                if self.mirrored() {
                    part = 1. - part;
                }
                let part = part.clamp(0., 1.);
                self.change(id, span.min + part * (span.max - span.min))
            }
            Some(Widget::Number { .. }) if start => match self.stepper(id, x, y) {
                Some(steps) => self.change_by(id, steps),
                None => false,
            },
            Some(&Widget::Splitter { target, axis, .. }) => {
                let at = if axis == Axis::Horizontal { x } else { y };
                let sign = self.split_sign(id, target, axis);
                let size = self.length(target, axis).unwrap_or(0.);
                let Some(Widget::Splitter { grab, .. }) = self.state_mut(id) else {
                    return false;
                };
                if start {
                    *grab = Some((at, size));
                    return false;
                }
                let Some((from, size)) = *grab else {
                    return false;
                };
                self.change(id, size + f64::from((at - from) * sign))
            }
            _ => self.drag_bar(id),
        }
    }
    /// 1 when the target grows towards the right or bottom.
    fn split_sign(&self, handle: Id, target: Id, axis: Axis) -> f32 {
        let start = |id| {
            let r = self.bounds(id).unwrap_or_default();
            if axis == Axis::Horizontal { r.x } else { r.y }
        };
        if start(target) > start(handle) {
            -1.
        } else {
            1.
        }
    }
    /// Step for a position on the buttons of a number field.
    pub(super) fn stepper(&self, id: Id, x: f32, y: f32) -> Option<f64> {
        if !matches!(self.state(id), Some(Widget::Number { .. })) {
            return None;
        }
        let r = self.bounds(id)?;
        let part = Rect::new(r.w - STEPPER, 0., STEPPER, r.h);
        let area = self.inside(r, part);
        area.contains(x, y)
            .then_some(if y < r.y + r.h * 0.5 { 1. } else { -1. })
    }

    /// Requests of assistive technology that only these controls know.
    pub(super) fn widget_action(&mut self, id: Id, action: Action) -> bool {
        if !self.interactive(id) {
            return false;
        }
        if let Some(changed) = self.submenu_action(id, action) {
            return changed;
        }
        match (action, self.state(id)) {
            (Action::Increment, _) => self.change_by(id, 1.),
            (Action::Decrement, _) => self.change_by(id, -1.),
            (Action::Expand, Some(Widget::Combo { .. })) => {
                !self.is_expanded(id) && self.operate(id, false)
            }
            (Action::Collapse, Some(Widget::Combo { .. })) => {
                self.is_expanded(id) && self.close_popups()
            }
            (Action::Expand, Some(Widget::Branch { .. })) => self.open_branch(id, true),
            (Action::Collapse, Some(Widget::Branch { .. })) => self.open_branch(id, false),
            _ => false,
        }
    }
    pub(super) fn set_by_user(&mut self, id: Id, value: f64) -> bool {
        self.interactive(id) && self.change(id, value)
    }
    pub(super) fn describe_widget(&self, id: Id, active: bool, node: &mut Node) {
        let Some(slot) = self.slot(id) else { return };
        let c = self.controls.content(slot);
        let Some(widget) = c.widget.as_deref() else {
            return;
        };
        let range = |node: &mut Node, span: &Span, value: f64| {
            node.set_min_numeric_value(span.min);
            node.set_max_numeric_value(span.max);
            node.set_numeric_value(value);
            node.set_numeric_value_step(span.stride());
            node.set_numeric_value_jump(span.stride() * 10.);
            if active && !self.locked(id) {
                node.add_action(Action::Increment);
                node.add_action(Action::Decrement);
                node.add_action(Action::SetValue);
            }
        };
        // Their own activation means nothing.
        let idle = |node: &mut Node| {
            node.remove_action(Action::Click);
            node.clear_label();
            if let Some(name) = &c.name {
                node.set_label(name.as_str());
            }
        };
        match widget {
            Widget::Check(state) => {
                node.set_role(Role::CheckBox);
                node.set_toggled(match state {
                    Check::Off => Toggled::False,
                    Check::On => Toggled::True,
                    Check::Mixed => Toggled::Mixed,
                });
            }
            Widget::Switch(on) => {
                node.set_role(Role::Switch);
                node.set_toggled((*on).into());
            }
            Widget::Item { tab } => {
                let on = self.is_chosen(id);
                if *tab {
                    node.set_role(Role::Tab);
                    node.set_selected(on);
                } else {
                    node.set_role(Role::RadioButton);
                    node.set_toggled(on.into());
                }
            }
            Widget::Choices { tabs, .. } => {
                node.set_role(if *tabs {
                    Role::TabList
                } else {
                    Role::RadioGroup
                });
                node.set_orientation(if *tabs {
                    Orientation::Horizontal
                } else {
                    Orientation::Vertical
                });
            }
            Widget::Slider(span) => {
                node.set_role(Role::Slider);
                node.set_orientation(Orientation::Horizontal);
                idle(node);
                range(node, span, span.value);
            }
            Widget::Number { span, .. } => {
                node.set_role(Role::SpinButton);
                range(node, span, span.value);
            }
            Widget::Combo { .. } => {
                node.set_role(Role::ComboBox);
                node.clear_label();
                if let Some(name) = &c.name {
                    node.set_label(name.as_str());
                }
                node.set_value(c.text.as_str());
                if let Some(hint) = &c.placeholder {
                    node.set_placeholder(hint.as_str());
                }
                let open = self.is_expanded(id);
                node.set_expanded(open);
                node.set_has_popup(HasPopup::Listbox);
                // An open list is modal, but may still be closed from here.
                if active || open {
                    node.add_action(if open {
                        Action::Collapse
                    } else {
                        Action::Expand
                    });
                }
            }
            Widget::Link => node.set_role(Role::Link),
            Widget::Picture { .. } => {
                if c.name.as_deref().is_none_or(str::is_empty) {
                    node.set_role(Role::GenericContainer);
                    node.clear_label();
                } else {
                    node.set_role(Role::Image);
                }
            }
            Widget::Progress(part) => {
                node.set_role(Role::ProgressIndicator);
                node.clear_value();
                if let Some(part) = part {
                    node.set_min_numeric_value(0.);
                    node.set_max_numeric_value(100.);
                    node.set_numeric_value(part * 100.);
                }
            }
            Widget::Splitter { span, axis, .. } => {
                node.set_role(Role::Splitter);
                idle(node);
                // The line itself runs across the direction it moves in.
                node.set_orientation(if *axis == Axis::Horizontal {
                    Orientation::Vertical
                } else {
                    Orientation::Horizontal
                });
                range(node, span, self.value(id).unwrap_or(span.min));
            }
            Widget::Tree(tree) => self.describe_tree(tree, active, node),
            Widget::Rows { current, multiple } => {
                if active {
                    node.add_action(Action::Focus);
                }
                if *multiple {
                    node.set_multiselectable();
                }
                if let Some(row) = current.filter(|&row| self.slot(row).is_some()) {
                    node.set_active_descendant(row.node());
                }
            }
            Widget::Branch {
                level,
                position,
                siblings,
                open,
                selected,
            } => {
                node.set_role(Role::TreeItem);
                node.set_level(level + 1);
                node.set_position_in_set(*position);
                node.set_size_of_set(*siblings);
                node.set_selected(*selected);
                if let Some(open) = *open {
                    node.set_expanded(open);
                    if active {
                        let action = if open {
                            Action::Collapse
                        } else {
                            Action::Expand
                        };
                        node.add_action(action);
                    }
                }
            }
        }
    }
}
fn round(value: f64, decimals: usize) -> f64 {
    let unit = 10f64.powi(decimals as i32);
    let rounded = (value * unit).round() / unit;
    if rounded.is_finite() { rounded } else { value }
}
