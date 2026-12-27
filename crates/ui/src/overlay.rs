//! Everything above the page: menus, combo box lists, tooltips and dialogs.
//! They share one placement, one stack that decides who gets input, and one
//! clock that the host reads.
use super::*;
use accesskit::Action;
use std::time::{Duration, Instant};

/// Groups that get input together, for example a menu and its open submenu.
struct Scope {
    groups: Vec<Id>,
    /// Set by the application with [`Ui::set_modal`].
    fixed: bool,
}
/// Only the last scope gets input. Without any, everything does.
#[derive(Default)]
pub(super) struct Modal(Vec<Scope>);
impl Modal {
    pub fn is_none(&self) -> bool {
        self.0.is_empty()
    }
    pub fn holds(&self, id: Id) -> bool {
        self.0.last().is_some_and(|s| s.groups.contains(&id))
    }
    pub fn groups(&self) -> &[Id] {
        self.0.last().map_or(&[], |s| &s.groups)
    }
    /// Returns whether the active scope changed.
    pub fn remove(&mut self, id: Id) -> bool {
        let active = self.holds(id);
        for scope in &mut self.0 {
            scope.groups.retain(|&g| g != id);
        }
        self.0.retain(|s| !s.groups.is_empty());
        active
    }
    pub fn set_fixed(&mut self, group: Option<Id>) {
        self.0.retain(|s| !s.fixed);
        self.0.extend(group.map(|g| Scope {
            groups: vec![g],
            fixed: true,
        }));
    }
    pub fn push(&mut self, group: Id, join: bool) {
        match self.0.last_mut() {
            Some(top) if join => top.groups.push(group),
            _ => self.0.push(Scope {
                groups: vec![group],
                fixed: false,
            }),
        }
    }
}

/// Where a pop-up prefers to be next to its owner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Side {
    Below,
    /// Behind the owner in reading direction.
    After,
}
/// Rectangle of a pop-up inside the window. It goes to the opposite side when
/// there is not enough room, and moves over its owner as the last resort.
pub(super) fn beside(
    owner: Rect,
    (w, h): (f32, f32),
    side: Side,
    window: Rect,
    mirrored: bool,
) -> Rect {
    let (w, h) = (w.min(window.w), h.min(window.h));
    let (right, bottom) = (window.x + window.w, window.y + window.h);
    let (end_x, end_y) = (owner.x + owner.w, owner.y + owner.h);
    let pick = |first: f32, second: f32, fits: &dyn Fn(f32) -> bool| {
        if fits(first) || !fits(second) {
            first
        } else {
            second
        }
    };
    let (x, y) = match side {
        Side::Below => {
            let x = if mirrored { end_x - w } else { owner.x };
            let fits = |y: f32| y >= window.y && y + h <= bottom;
            (x, pick(end_y, owner.y - h, &fits))
        }
        Side::After => {
            let fits = |x: f32| x >= window.x && x + w <= right;
            let x = if mirrored {
                pick(owner.x - w, end_x, &fits)
            } else {
                pick(end_x, owner.x - w, &fits)
            };
            (x, owner.y)
        }
    };
    Rect::new(
        x.min(right - w).max(window.x),
        y.min(bottom - h).max(window.y),
        w,
        h,
    )
}

/// An open list with its items. Each submenu is one more of them.
pub(super) struct Popup {
    pub list: Menu,
    items: Vec<MenuItem>,
    owner: Id,
    combo: bool,
    /// Item of the level above that opened this one.
    from: Option<usize>,
}
struct Dialog {
    /// Covers the window behind the panel.
    scrim: Id,
    panel: Id,
    previous: Option<Id>,
    default: Option<Id>,
    /// Nothing inside had the focus yet.
    fresh: bool,
}
/// Something that happens after a while unless it is cancelled.
struct Delay<T> {
    what: T,
    /// Unknown until the host tells the time.
    since: Option<Instant>,
    after: Duration,
}
impl<T> Delay<T> {
    fn new(what: T, millis: u64) -> Self {
        Self {
            what,
            since: None,
            after: Duration::from_millis(millis),
        }
    }
    fn due(&mut self, now: Instant) -> bool {
        now.saturating_duration_since(*self.since.get_or_insert(now)) >= self.after
    }
    fn deadline(&self) -> Option<Instant> {
        self.since.map(|s| s + self.after)
    }
}
#[derive(Default)]
pub(super) struct Overlays {
    pub popups: Vec<Popup>,
    dialogs: Vec<Dialog>,
    /// Control whose tooltip is due, was shown or was dismissed.
    aimed: Option<Id>,
    waiting: Option<Delay<Id>>,
    /// What the place of the tooltip depends on. Its own size is left out,
    /// as rounding to pixels makes it depend on the place in turn.
    placed: Option<(Rect, Rect, bool)>,
    /// Owner, panel and label.
    tip: Option<(Id, Id, Id)>,
    /// Item under the pointer that opens or closes submenus.
    entered: Option<Delay<Id>>,
    typed: Option<Delay<String>>,
}
const TIP: u64 = 600;
const SUBMENU: u64 = 250;
const TYPING: u64 = 1000;

/// Border and face of a pop-up. The first one is the group to remove.
pub(super) fn frame(ui: &mut Ui, r: Rect) -> (Id, Id) {
    let radius = ui.theme.radius.min(8.);
    let border = ui.panel(r, Paint(Ink::Foreground, 60), radius);
    ui.raise(border);
    let face = ui.panel(r.inset(1.), Paint(Ink::Surface, 255), radius - 1.);
    ui.set_parent(face, Some(border));
    (border, face)
}

impl Ui {
    /// Paint a control above the page, whatever is created later.
    fn raise(&mut self, id: Id) {
        if let Some(slot) = self.slot(id) {
            self.controls.raise(slot, true);
            self.mark(id);
        }
    }
    pub(super) fn window(&self) -> Rect {
        let v = self.arrange.window.or(self.painted.map(|p| p.0));
        v.map_or(Rect::default(), |v| v.bounds())
    }

    /// Open a menu that belongs to a control, below it or with a corner at a
    /// position in the window. It handles all input until the user chooses an
    /// item, which is reported as [`Event::Chosen`] for `owner`, or leaves it.
    /// Items may have [submenus](MenuItem::submenu). Returns false without
    /// items or before the first layout or frame.
    ///
    /// ```
    /// # use nativyra_ui::*;
    /// # let mut ui = Ui::default();
    /// # ui.layout(&mut Text::default(), Viewport::new(400, 300, 1.).unwrap());
    /// let file = ui.button("File", Style::Normal);
    /// # ui.set_bounds(file, Rect::new(0., 0., 50., 30.));
    /// let recent = vec![MenuItem::new("a.txt"), MenuItem::new("b.txt")];
    /// let items = vec![
    ///     MenuItem::new("New").hint("Ctrl+N"),
    ///     MenuItem::new("Recent").submenu(recent),
    /// ];
    /// assert!(ui.open_menu(file, None, 180., items));
    /// // The user goes to the second item, into its submenu and takes the
    /// // first item there.
    /// for key in [Press::Down, Press::Down, Press::Right, Press::Enter] {
    ///     ui.key(key);
    /// }
    /// let path = vec![1, 0];
    /// assert_eq!(ui.next_event(), Some(Event::Chosen { id: file, path }));
    /// ```
    pub fn open_menu(
        &mut self,
        owner: Id,
        at: Option<(f32, f32)>,
        width: f32,
        items: Vec<MenuItem>,
    ) -> bool {
        let owner_rect = match (at, self.bounds(owner)) {
            (Some((x, y)), Some(_)) => Rect::new(x, y, 0., 0.),
            (None, Some(r)) => r,
            _ => return false,
        };
        // The width is meant for the normal size of text.
        self.open_list(owner, owner_rect, width * self.text_scale, items, None)
    }
    /// `selected` makes it the list of a combo box.
    pub(super) fn open_list(
        &mut self,
        owner: Id,
        beside: Rect,
        width: f32,
        items: Vec<MenuItem>,
        selected: Option<Option<usize>>,
    ) -> bool {
        self.close_popups();
        let window = self.window();
        if items.is_empty() || !window.valid() || !width.is_finite() {
            return false;
        }
        let mut list = Menu::default();
        list.show(self, &items, beside, Side::Below, width, window, selected);
        if let Some(Some(selected)) = selected {
            list.focus(self, selected);
        }
        self.overlays.popups.push(Popup {
            list,
            items,
            owner,
            combo: selected.is_some(),
            from: None,
        });
        self.touch_id(owner);
        true
    }
    /// Close every menu and combo box list. Returns whether any was open.
    pub fn close_popups(&mut self) -> bool {
        let open = !self.overlays.popups.is_empty();
        while self.close_level() {}
        open
    }
    fn close_level(&mut self) -> bool {
        let Some(mut popup) = self.overlays.popups.pop() else {
            return false;
        };
        let above = self.overlays.popups.last();
        if let Some(row) = popup.from.and_then(|i| above?.list.item(i)) {
            self.set_kind(row, Kind::Submenu(false));
        }
        self.overlays.entered = None;
        self.overlays.typed = None;
        popup.list.close(self);
        self.touch_id(popup.owner);
        true
    }
    /// Whether a menu or list belonging to a control is open.
    pub fn is_expanded(&self, id: Id) -> bool {
        self.overlays.popups.first().is_some_and(|p| p.owner == id)
    }
    /// Level and index of an item in an open list.
    fn item(&self, id: Id) -> Option<(usize, usize)> {
        let levels = self.overlays.popups.iter().enumerate();
        levels
            .rev()
            .find_map(|(level, p)| Some((level, p.list.index(id)?)))
    }
    fn open_submenu(&mut self, level: usize, index: usize, keyboard: bool) -> bool {
        while self.overlays.popups.len() > level + 1 {
            self.close_level();
        }
        let Some(popup) = self.overlays.popups.get(level) else {
            return false;
        };
        let items = popup.items[index].items.clone();
        let Some(row) = popup.list.item(index) else {
            return false;
        };
        let (owner, width) = (popup.owner, popup.list.width());
        if items.is_empty() || !self.interactive(row) {
            return false;
        }
        // Submenus close back to the item they came from.
        self.input(Input::Focus(row));
        let r = self.bounds(row).unwrap_or_default();
        let window = self.window();
        let mut list = Menu::default();
        list.show(self, &items, r, Side::After, width, window, None);
        if keyboard {
            list.step(self, false);
        }
        self.overlays.popups.push(Popup {
            list,
            items,
            owner,
            combo: false,
            from: Some(index),
        });
        self.set_kind(row, Kind::Submenu(true));
        true
    }
    /// Open or close a submenu for assistive technology. None for others.
    pub(super) fn submenu_action(&mut self, id: Id, action: Action) -> Option<bool> {
        let Some(Kind::Submenu(open)) = self.control(id).kind else {
            return None;
        };
        let (level, index) = self.item(id)?;
        Some(match action {
            Action::Expand => !open && self.open_submenu(level, index, true),
            Action::Collapse if open => {
                while self.overlays.popups.len() > level + 1 {
                    self.close_level();
                }
                true
            }
            _ => false,
        })
    }
    /// Handle the activation of an item. False for other controls.
    pub(super) fn choose(&mut self, id: Id, keyboard: bool) -> bool {
        let Some((level, index)) = self.item(id) else {
            return false;
        };
        if self.open_submenu(level, index, keyboard) {
            return true;
        }
        let popups = &self.overlays.popups;
        let (owner, combo) = (popups[level].owner, popups[level].combo);
        let mut path: Vec<usize> = popups[..=level].iter().filter_map(|p| p.from).collect();
        path.push(index);
        self.close_popups();
        if combo {
            self.pick(owner, index);
        } else {
            self.events.push(Event::Chosen { id: owner, path });
        }
        true
    }
    /// The item under the pointer changed.
    pub(super) fn enter_item(&mut self) {
        let item = self.hover.filter(|&id| self.item(id).is_some());
        let Some(id) = item else {
            self.overlays.entered = None;
            return;
        };
        if self.overlays.entered.as_ref().is_none_or(|e| e.what != id) {
            self.overlays.entered = Some(Delay::new(id, SUBMENU));
        }
    }
    /// Keys while a list is open. It takes all of them.
    pub(super) fn popup_key(&mut self, key: Press) -> bool {
        let Some(top) = self.overlays.popups.last() else {
            return false;
        };
        let (into, out) = if self.mirrored() {
            (Press::Left, Press::Right)
        } else {
            (Press::Right, Press::Left)
        };
        let step = match key {
            Press::Up => Step::Up,
            Press::Down => Step::Down,
            Press::PageUp => Step::PageUp,
            Press::PageDown => Step::PageDown,
            Press::Home => Step::First,
            Press::End => Step::Last,
            Press::Enter => {
                if let Some(id) = self.focus {
                    self.choose(id, true);
                }
                return true;
            }
            Press::Escape => {
                self.close_level();
                return true;
            }
            Press::Char(c) => {
                let count = top.items.len();
                let current = self.focus.and_then(|id| self.item(id)).map(|i| i.1);
                let found = self.type_ahead(c, current, count, |ui, i| {
                    let top = ui.overlays.popups.last();
                    top.map_or("", |top| &top.items[i].label)
                });
                if let Some(i) = found
                    && let Some(popup) = self.overlays.popups.pop()
                {
                    popup.list.focus(self, i);
                    self.overlays.popups.push(popup);
                }
                return true;
            }
            key if key == into => {
                if let Some((level, index)) = self.focus.and_then(|id| self.item(id)) {
                    self.open_submenu(level, index, true);
                }
                return true;
            }
            key if key == out => {
                if self.overlays.popups.len() > 1 {
                    self.close_level();
                }
                return true;
            }
            _ => return true,
        };
        if let Some(popup) = self.overlays.popups.pop() {
            popup.list.navigate(self, step);
            self.overlays.popups.push(popup);
        }
        true
    }
    /// Wheel over an open list. None without one, as nothing behind it may
    /// move then.
    pub(super) fn popup_wheel(&mut self, pixels: f64) -> Option<bool> {
        let (x, y) = self.pointer?;
        let popups = std::mem::take(&mut self.overlays.popups);
        let under = popups.iter().rev().find(|p| p.list.contains(x, y));
        let moved = under.is_some_and(|p| p.list.scroll(self, pixels));
        let any = !popups.is_empty();
        self.overlays.popups = popups;
        any.then_some(moved)
    }

    /// Index of the text that starts with what was typed in quick succession.
    /// The same letter again goes to the next one.
    pub(super) fn type_ahead(
        &mut self,
        c: char,
        current: Option<usize>,
        count: usize,
        label: impl Fn(&Self, usize) -> &str,
    ) -> Option<usize> {
        if c.is_control() || count == 0 {
            return None;
        }
        let mut typed = match self.overlays.typed.take() {
            Some(old) => old.what,
            None => String::new(),
        };
        typed.extend(c.to_lowercase());
        let first = c.to_lowercase().to_string();
        let repeated = typed.len() > first.len() && typed.replace(&first, "").is_empty();
        let wanted = if repeated { &first } else { &typed };
        // A longer beginning may still fit where the search is already.
        let ahead = usize::from(*wanted == first);
        let start = current.map_or(0, |i| i + ahead);
        let begins = |label: &str| {
            let mut letters = label.chars().flat_map(char::to_lowercase);
            wanted.chars().all(|c| letters.next() == Some(c))
        };
        let found = (0..count)
            .map(|i| (start + i) % count)
            .find(|&i| begins(label(self, i)));
        self.overlays.typed = Some(Delay::new(typed, TYPING));
        found
    }

    /// Short explanation shown when the pointer rests on a control or the
    /// keyboard focus gets there. Assistive technology reads it as the
    /// description. An empty text removes it. Hosts have to call
    /// [`tick`](Self::tick).
    ///
    /// ```
    /// # use nativyra_ui::*;
    /// # use std::time::{Duration, Instant};
    /// # let mut ui = Ui::default();
    /// let save = ui.button("Save", Style::Normal);
    /// # ui.set_bounds(save, Rect::new(0., 0., 50., 30.));
    /// ui.set_tooltip(save, "Write all changes to disk");
    /// ui.input(Input::Move(5., 5.));
    /// // What a host does:
    /// ui.tick(Instant::now());
    /// let wake = ui.deadline().unwrap();
    /// assert!(ui.tick(wake) && ui.tooltip() == Some(save));
    /// ```
    pub fn set_tooltip(&mut self, id: Id, text: impl Into<String>) {
        let text = text.into();
        let Some(slot) = self.slot(id) else { return };
        let c = self.controls.content_mut(slot);
        let text = (!text.is_empty()).then_some(text);
        if c.tooltip != text {
            c.tooltip = text;
            self.touch(slot, Stale::Own);
            self.hide_tip();
            self.overlays.aimed = None;
        }
    }
    /// The control whose tooltip is on screen.
    pub fn tooltip(&self) -> Option<Id> {
        self.overlays.tip.map(|t| t.0)
    }
    pub(super) fn hide_tip(&mut self) -> bool {
        self.overlays.waiting = None;
        let tip = self.overlays.tip.take();
        tip.is_some_and(|t| self.remove(t.1))
    }
    /// Follow the pointer or keyboard focus after input. Returns whether a
    /// tooltip disappeared.
    pub(super) fn aim(&mut self) -> bool {
        let explained = |id: &Id| {
            let slot = self.slot(*id);
            slot.is_some_and(|s| self.controls.content(s).tooltip.is_some())
        };
        let focus = self.focus.filter(|_| self.keyboard);
        let aimed = self.hover.or(focus).filter(explained);
        if aimed == self.overlays.aimed {
            return false;
        }
        let hidden = self.hide_tip();
        self.overlays.aimed = aimed;
        self.overlays.waiting = aimed.map(|id| Delay::new(id, TIP));
        hidden
    }
    fn show_tip(&mut self, owner: Id) {
        let text = self.slot(owner).and_then(|s| {
            let c = self.controls.content(s);
            c.tooltip.clone()
        });
        let Some(text) = text else { return };
        // It is measured by the layout and gets its position there.
        let panel = self.panel(Rect::default(), Paint(Ink::Foreground, 60), 5.);
        self.raise(panel);
        self.set_kind(panel, Kind::Tooltip);
        if let Some(slot) = self.slot(panel) {
            self.controls.node_mut(slot).pass = true;
        }
        self.set_layout(
            panel,
            Some(Layout {
                padding: Edges::all(1.),
                absolute: Some(Insets::default()),
                ..Layout::stack()
            }),
        );
        let face = self.panel(Rect::default(), Paint(Ink::Surface, 255), 4.);
        if let Some(slot) = self.slot(face) {
            self.controls.node_mut(slot).pass = true;
        }
        self.set_parent(face, Some(panel));
        self.set_layout(
            face,
            Some(Layout {
                padding: Edges::xy(8., 4.),
                ..Layout::stack()
            }),
        );
        let label = self.label(text, 13., Align::Start);
        self.set_parent(label, Some(face));
        self.set_layout(label, Some(Layout::default()));
        self.overlays.tip = Some((owner, panel, label));
        self.overlays.placed = None;
    }
    /// Move a tooltip next to its control once its size is known. Returns
    /// whether that needs another layout.
    pub(super) fn place_tip(&mut self) -> bool {
        let Some((owner, panel, _)) = self.overlays.tip else {
            return false;
        };
        let (Some(mut near), Some(size)) = (self.bounds(owner), self.bounds(panel)) else {
            return self.hide_tip();
        };
        if !near.valid() {
            return self.hide_tip();
        }
        near.y -= 4.;
        near.h += 8.;
        let window = self.window();
        let from = Some((near, window, self.mirrored()));
        if std::mem::replace(&mut self.overlays.placed, from) == from {
            return false;
        }
        let r = beside(near, (size.w, size.h), Side::Below, window, self.mirrored());
        // Insets count from the reading side.
        let start = if self.mirrored() {
            window.x + window.w - r.x - r.w
        } else {
            r.x - window.x
        };
        let place = Insets {
            start: Some(start),
            top: Some(r.y - window.y),
            ..Default::default()
        };
        self.adjust(panel, |l| l.absolute = Some(place))
    }

    /// For hosts: let time pass. Call it after input was handled and when the
    /// [`deadline`](Self::deadline) is reached. Returns whether to redraw.
    pub fn tick(&mut self, now: Instant) -> bool {
        if self.overlays.typed.as_mut().is_some_and(|t| t.due(now)) {
            self.overlays.typed = None;
        }
        let mut changed = false;
        if let Some(waiting) = &mut self.overlays.waiting
            && waiting.due(now)
        {
            let owner = waiting.what;
            self.overlays.waiting = None;
            if self.interactive(owner) {
                self.show_tip(owner);
                changed = true;
            }
        }
        if let Some(entered) = &mut self.overlays.entered
            && entered.due(now)
        {
            let id = entered.what;
            // Stays set, so that resting there does not count again.
            entered.after = Duration::MAX;
            if let Some((level, index)) = self.item(id) {
                let above = self.overlays.popups.get(level + 1);
                if above.is_none_or(|p| p.from != Some(index)) {
                    let open = self.overlays.popups.len();
                    changed |= self.open_submenu(level, index, false)
                        || open != self.overlays.popups.len();
                }
            }
        }
        changed
    }
    /// For hosts: when to call [`tick`](Self::tick) next, if nothing else
    /// happens before.
    pub fn deadline(&self) -> Option<Instant> {
        let o = &self.overlays;
        [
            o.waiting.as_ref().and_then(Delay::deadline),
            o.typed.as_ref().and_then(Delay::deadline),
            o.entered
                .as_ref()
                .filter(|e| e.after != Duration::MAX)
                .and_then(Delay::deadline),
        ]
        .into_iter()
        .flatten()
        .min()
    }

    /// Open an empty dialog in the middle of the window and return the group
    /// for its content, which `layout` arranges. Nothing behind it can be used
    /// until [`close_dialog`](Self::close_dialog). The focus goes to its first
    /// control and returns when it closes. Escape reports
    /// [`Event::Dismissed`]. Give it a name for assistive technology.
    ///
    /// ```
    /// # use nativyra_ui::*;
    /// # let mut ui = Ui::default();
    /// let dialog = ui.open_dialog("Delete file?", Layout::column(12.));
    /// ui.build(dialog, |b| {
    ///     b.label("This cannot be undone.");
    ///     let delete = b.button("Delete").id();
    ///     b.ui().set_default(dialog, delete);
    /// });
    /// ui.layout(&mut Text::default(), Viewport::new(400, 300, 1.).unwrap());
    /// ui.key(Press::Escape);
    /// assert_eq!(ui.next_event(), Some(Event::Dismissed(dialog)));
    /// ui.close_dialog(dialog);
    /// ```
    pub fn open_dialog(&mut self, name: impl Into<String>, layout: Layout) -> Id {
        self.close_popups();
        self.hide_tip();
        let scrim = self.panel(self.window(), Paint(Ink::Rgb(0), 120), 0.);
        self.raise(scrim);
        self.set_layout(scrim, Some(Layout::stack()));
        let panel = self.panel(Rect::default(), Paint(Ink::Surface, 255), 10.);
        self.set_parent(panel, Some(scrim));
        self.set_kind(panel, Kind::Dialog);
        let border = Some((1., Paint(Ink::Foreground, 110)));
        self.set_look(
            panel,
            Look {
                border,
                ..Default::default()
            },
        );
        self.set_name(panel, name);
        let mut layout = Layout {
            align_self: Some(Place::Center),
            justify_self: Place::Center,
            ..layout
        };
        if layout.padding == Edges::default() {
            layout.padding = Edges::all(16.);
        }
        self.set_layout(panel, Some(layout));
        let previous = self.focus;
        self.push_modal(panel, false);
        self.overlays.dialogs.push(Dialog {
            scrim,
            panel,
            previous,
            default: None,
            fresh: true,
        });
        panel
    }
    /// The button that Enter activates in a dialog when the focus is not on
    /// another one. It also gets the first focus, unless the dialog starts
    /// with a text field.
    pub fn set_default(&mut self, dialog: Id, button: Id) -> bool {
        let found = self.overlays.dialogs.iter_mut().find(|d| d.panel == dialog);
        found.map(|d| d.default = Some(button)).is_some()
    }
    /// Remove a dialog with its content. Removing its group does the same.
    pub fn close_dialog(&mut self, dialog: Id) -> bool {
        let dialogs = &mut self.overlays.dialogs;
        let Some(i) = dialogs.iter().position(|d| d.panel == dialog) else {
            return false;
        };
        let dialog = dialogs.remove(i);
        self.close_popups();
        self.remove(dialog.scrim);
        if let Some(id) = dialog.previous {
            self.input(Input::Focus(id));
        }
        true
    }
    pub(super) fn is_dialog(&self, id: Id) -> bool {
        self.overlays.dialogs.iter().any(|d| d.panel == id)
    }
    /// Give the focus to a dialog that just got its content.
    pub(super) fn enter_dialog(&mut self) {
        let Some(dialog) = self.overlays.dialogs.last_mut() else {
            return;
        };
        if std::mem::take(&mut dialog.fresh) && self.focus.is_none() {
            let default = dialog.default;
            let first = self.next_focus(false);
            let typing = first.is_some_and(|id| self.control(id).editor.is_some());
            let default = default.filter(|&id| !typing && self.interactive(id));
            self.focus = default.or(first);
            if let Some(id) = self.focus {
                self.mark(id);
            }
        }
    }
    pub(super) fn dialog_key(&mut self, key: Press) -> Option<Response> {
        let dialog = self.overlays.dialogs.last()?;
        let (panel, default) = (dialog.panel, dialog.default);
        if !self.modal.holds(panel) {
            return None;
        }
        match key {
            Press::Escape => {
                self.events.push(Event::Dismissed(panel));
                Some(Response {
                    changed: true,
                    ..Default::default()
                })
            }
            Press::Enter => {
                // A focused button keeps its own meaning.
                let button = self.focus.is_some_and(|id| {
                    let c = self.control(id);
                    let link = matches!(c.widget.as_deref(), Some(widget::Widget::Link));
                    c.button.is_some() && (c.widget.is_none() || link)
                });
                let default = default.filter(|&d| !button && self.interactive(d))?;
                Some(self.input(Input::Click(default)))
            }
            _ => None,
        }
    }
    pub(super) fn push_modal(&mut self, group: Id, join: bool) {
        self.modal.push(group, join);
        self.modal_changed();
    }
    /// Close what belongs to controls that no longer exist.
    pub(super) fn drop_orphans(&mut self) {
        let gone = |ui: &Self, id: Id| ui.slot(id).is_none();
        let first = self.overlays.popups.first();
        if first.is_some_and(|p| gone(self, p.owner)) {
            self.close_popups();
        }
        if self.overlays.tip.is_some_and(|t| gone(self, t.0)) {
            self.hide_tip();
        }
        let dialogs = self.overlays.dialogs.iter();
        let dead: Vec<Id> = dialogs
            .filter(|d| gone(self, d.panel))
            .map(|d| d.panel)
            .collect();
        for id in dead {
            self.close_dialog(id);
        }
    }
}
