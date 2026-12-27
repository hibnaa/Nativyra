//! Pop-up menu for context menus and drop-down choices. While open it owns
//! all input. Arrow keys map to [`Menu::step`], Home, End and Page keys to
//! [`Menu::navigate`], the wheel to [`Menu::scroll`], Escape and presses
//! outside to [`Menu::close`].
use super::{overlay::Side, *};

#[derive(Clone, Debug, Default)]
pub struct MenuItem {
    pub label: String,
    /// Shown right-aligned, for example `Ctrl+C`.
    pub hint: String,
    pub disabled: bool,
    pub checked: bool,
    /// Announced as an item that can be checked, whether or not it is.
    pub checkable: bool,
    /// A line between groups of items. It cannot be reached or activated but
    /// counts for [`Menu::index`].
    pub separator: bool,
    /// Opened beside the item by [`Ui::open_menu`]. A [`Menu`] of its own
    /// only shows that there is one.
    pub items: Vec<MenuItem>,
}
impl MenuItem {
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            ..Default::default()
        }
    }
    pub fn separator() -> Self {
        Self {
            separator: true,
            ..Default::default()
        }
    }
    pub fn submenu(mut self, items: Vec<MenuItem>) -> Self {
        self.items = items;
        self
    }
    pub fn hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = hint.into();
        self
    }
    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = checked;
        self.checkable = true;
        self
    }
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.disabled = !enabled;
        self
    }
}
#[derive(Default)]
pub struct Menu {
    panel: Option<Id>,
    /// Holds the items and draws the scroll position.
    face: Option<Id>,
    items: Vec<Id>,
    /// Top of every item and the end of the last, relative to the first.
    tops: Vec<f32>,
    /// Bounds of the whole menu.
    view: Rect,
    previous: Option<Id>,
    /// Scale of the text when it was opened.
    scale: f32,
}
const ROW: f32 = 30.;
const LINE: f32 = 9.;
const PAD: f32 = 5.;
impl Menu {
    pub fn is_open(&self) -> bool {
        self.panel.is_some()
    }
    /// Show at `at`, moved so that it stays within `window`. A menu taller
    /// than the window scrolls.
    pub fn open(
        &mut self,
        ui: &mut Ui,
        items: &[MenuItem],
        at: (f32, f32),
        width: f32,
        window: Rect,
    ) {
        self.close(ui);
        self.scale = ui.text_scale;
        let at = Rect::new(at.0, at.1, 0., 0.);
        let at = Rect {
            // A menu that does not fit moves instead of changing sides.
            y: at.y.min(window.y + window.h - self.measure(items, window)),
            ..at
        };
        self.show(ui, items, at, Side::Below, width, window, None);
    }
    /// Set the places of all items. Returns the height of the menu.
    fn measure(&mut self, items: &[MenuItem], window: Rect) -> f32 {
        self.tops.clear();
        let mut end = 0.;
        self.tops.push(end);
        for item in items {
            end += if item.separator { LINE } else { self.row() };
            self.tops.push(end);
        }
        (end + 2. * PAD).min(window.h)
    }
    /// Show next to a rectangle. `choice` turns the items into options of
    /// which one may be selected.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        items: &[MenuItem],
        beside: Rect,
        side: Side,
        width: f32,
        window: Rect,
        choice: Option<Option<usize>>,
    ) {
        self.previous = ui.focused();
        self.scale = ui.text_scale;
        let (tall, scale) = (self.row(), self.scale);
        let h = self.measure(items, window);
        self.view = overlay::beside(beside, (width, h), side, window, ui.mirrored());
        let w = self.view.w;
        let (border, face) = overlay::frame(ui, self.view);
        let list = choice.is_some();
        ui.set_kind(face, if list { Kind::ListBox } else { Kind::Menu });
        ui.set_size_of_set(face, items.iter().filter(|i| !i.separator).count());
        let mut position = 0;
        for (index, item) in items.iter().enumerate() {
            let row = Rect::new(0., 0., w - 2. * PAD, tall);
            if item.separator {
                let id = ui.label("", 1., Align::Start);
                ui.set_parent(id, Some(face));
                ui.set_kind(id, Kind::Separator);
                let line = Rect::new(0., LINE * 0.5, row.w, 1.);
                let paint = Paint(Ink::Foreground, 40);
                ui.set_pieces(id, vec![Piece::fill(line, 0., paint)]);
                self.items.push(id);
                continue;
            }
            let id = ui.button(item.label.as_str(), Style::Flat);
            ui.set_parent(id, Some(face));
            ui.set_position_in_set(id, position);
            position += 1;
            let mut pieces = vec![Piece::text(
                Rect::new(28., 0., row.w - 36., tall),
                item.label.as_str(),
                14. * scale,
                Paint::TEXT,
            )];
            if !item.hint.is_empty() {
                let hint = Rect::new(28., 0., row.w - 38., tall);
                let hint = Piece::text(hint, item.hint.as_str(), 12. * scale, Paint::MUTED);
                pieces.push(hint.aligned(Align::End));
            }
            if !item.items.is_empty() {
                let sign = if ui.mirrored() { "‹" } else { "›" };
                let end = Rect::new(28., 0., row.w - 38., tall);
                pieces.push(Piece::text(end, sign, 16. * scale, Paint::MUTED).aligned(Align::End));
            }
            if item.checked || choice.flatten() == Some(index) {
                let dot = Rect::new(11., tall * 0.5 - 3.5, 7., 7.);
                pieces.push(Piece::fill(dot, 3.5, Paint::ACCENT));
            }
            ui.set_kind(
                id,
                if list {
                    let selected = choice.flatten() == Some(index);
                    Kind::ListOption { selected }
                } else if !item.items.is_empty() {
                    Kind::Submenu(false)
                } else if item.checked || item.checkable {
                    Kind::MenuCheck(item.checked)
                } else {
                    Kind::MenuItem
                },
            );
            ui.set_pieces(id, pieces);
            ui.set_enabled(id, !item.disabled);
            self.items.push(id);
        }
        self.panel = Some(border);
        self.face = Some(face);
        self.place(ui, 0.);
        ui.push_modal(border, side == Side::After);
    }
    fn row(&self) -> f32 {
        (ROW * self.scale).round()
    }
    pub(super) fn width(&self) -> f32 {
        self.view.w
    }
    pub(super) fn contains(&self, x: f32, y: f32) -> bool {
        self.view.contains(x, y)
    }
    pub(super) fn item(&self, index: usize) -> Option<Id> {
        self.items.get(index).copied()
    }
    fn room(&self) -> f32 {
        self.view.h - 2. * PAD
    }
    /// Largest offset, zero when everything fits.
    fn limit(&self) -> f32 {
        let content = self.tops.last().copied().unwrap_or_default();
        (content - self.room()).max(0.)
    }
    fn offset(&self, ui: &Ui) -> f32 {
        let first = self.items.first().and_then(|&id| ui.bounds(id));
        first.map_or(0., |r| self.view.y + PAD - r.y)
    }
    fn place(&self, ui: &mut Ui, offset: f32) {
        let Rect { x, y, w, h } = self.view;
        for (id, span) in self.items.iter().zip(self.tops.windows(2)) {
            let top = y + PAD + span[0] - offset;
            ui.set_bounds(
                *id,
                Rect::new(x + PAD, top, w - 2. * PAD, span[1] - span[0]),
            );
        }
        let limit = self.limit();
        if limit > 0.
            && let Some(face) = self.face
        {
            let track = h - 2. - 2. * PAD;
            let size = (track * self.room() / (self.room() + limit)).max(12.);
            let top = PAD + (track - size) * offset / limit;
            let thumb = Rect::new(w - 2. - 4., top, 3., size);
            let paint = Paint(Ink::Foreground, 90);
            ui.set_pieces(face, vec![Piece::fill(thumb, 1.5, paint)]);
        }
    }
    /// Wheel movement in logical pixels, positive towards later items.
    /// Returns true when items moved.
    pub fn scroll(&self, ui: &mut Ui, pixels: f64) -> bool {
        let old = self.offset(ui);
        let new = (f64::from(old) + pixels).clamp(0., self.limit().into()) as f32;
        if !self.is_open() || new == old {
            return false;
        }
        self.place(ui, new);
        true
    }
    /// Index of an activated item. The menu stays open until closed.
    pub fn index(&self, id: Id) -> Option<usize> {
        self.items.iter().position(|&i| i == id)
    }
    /// Move the focus by one item, from the last to the first and back.
    pub fn step(&self, ui: &mut Ui, reverse: bool) {
        self.navigate(ui, if reverse { Step::Up } else { Step::Down });
    }
    /// Move the focus and scroll it into view. Disabled items and separators
    /// are skipped. Returns false when no item can take the focus.
    pub fn navigate(&self, ui: &mut Ui, step: Step) -> bool {
        let usable = |&i: &usize| {
            let slot = ui.slot(self.items[i]);
            slot.is_some_and(|s| {
                let node = ui.controls.node(s);
                node.target && node.enabled
            })
        };
        let usable: Vec<usize> = (0..self.items.len()).filter(usable).collect();
        let (Some(&first), Some(&last)) = (usable.first(), usable.last()) else {
            return false;
        };
        let current = ui.focused().and_then(|id| self.index(id));
        let after = |i| usable.iter().copied().find(|&u| u > i);
        let before = |i| usable.iter().copied().rev().find(|&u| u < i);
        // The farthest item within one page, or at least the next one.
        let page = |from: usize, down: bool| {
            let near =
                |&u: &usize| (self.tops[u] - self.tops[from]).abs() <= self.room() - self.row();
            if down {
                let far = usable.iter().copied().rfind(near).filter(|&u| u > from);
                far.or(after(from)).unwrap_or(last)
            } else {
                let far = usable.iter().copied().find(near).filter(|&u| u < from);
                far.or(before(from)).unwrap_or(first)
            }
        };
        let target = match (step, current) {
            (Step::First, _) | (Step::Down | Step::PageDown, None) => first,
            (Step::Last, _) | (Step::Up | Step::PageUp, None) => last,
            (Step::Down, Some(i)) => after(i).unwrap_or(first),
            (Step::Up, Some(i)) => before(i).unwrap_or(last),
            (Step::PageDown, Some(i)) => page(i, true),
            (Step::PageUp, Some(i)) => page(i, false),
        };
        self.show_item(ui, target, first, last);
        true
    }
    /// Move the focus to an item and scroll it into view.
    pub(super) fn focus(&self, ui: &mut Ui, index: usize) {
        if index < self.items.len() {
            self.show_item(ui, index, 0, self.items.len() - 1);
        }
    }
    fn show_item(&self, ui: &mut Ui, target: usize, first: usize, last: usize) {
        // Leading and trailing items without focus come along with their
        // neighbor, or they could never be seen from the keyboard.
        let top = if target == first {
            0.
        } else {
            self.tops[target]
        };
        let end = if target == last {
            self.items.len()
        } else {
            target + 1
        };
        let offset = self.offset(ui);
        let wanted = offset.max(self.tops[end] - self.room()).min(top);
        if wanted != offset {
            self.place(ui, wanted.clamp(0., self.limit()));
        }
        ui.focus_from_keyboard(self.items[target]);
    }
    /// Returns false when no menu was open. Restores the previous focus.
    pub fn close(&mut self, ui: &mut Ui) -> bool {
        let Some(panel) = self.panel.take() else {
            return false;
        };
        self.face = None;
        self.items.clear();
        ui.remove(panel);
        if let Some(id) = self.previous.take() {
            ui.input(Input::Focus(id));
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stays_inside_navigates_and_restores_focus() {
        let mut ui = Ui::default();
        let window = Rect::new(0., 0., 300., 200.);
        let button = ui.button("Open", Style::Normal);
        ui.set_bounds(button, Rect::new(0., 0., 50., 20.));
        ui.input(Input::Focus(button));
        let count = ui.controls.len();
        let mut menu = Menu::default();
        let items = [
            MenuItem::new("One").hint("Ctrl+1"),
            MenuItem::new("Two").enabled(false),
            MenuItem::new("Three").checked(true),
        ];
        menu.open(&mut ui, &items, (290., 190.), 160., window);
        let r = ui.bounds(menu.panel.unwrap()).unwrap();
        assert!(r.x + r.w <= 300. && r.y + r.h <= 200.);
        menu.step(&mut ui, false);
        assert_eq!(menu.index(ui.focused().unwrap()), Some(0));
        menu.step(&mut ui, false);
        assert_eq!(menu.index(ui.focused().unwrap()), Some(2));
        let id = ui.input(Input::Activate).activated.unwrap();
        assert_eq!(menu.index(id), Some(2));
        ui.input(Input::Move(5., 5.));
        assert!(ui.input(Input::Down).outside);
        assert!(menu.close(&mut ui) && !menu.close(&mut ui));
        assert_eq!((ui.focused(), ui.modal()), (Some(button), None));
        assert_eq!(ui.controls.len(), count);
    }
    #[test]
    fn tall_menu_scrolls_and_skips_what_cannot_be_chosen() {
        let mut ui = Ui::default();
        let window = Rect::new(0., 0., 200., 300.);
        let mut items = vec![MenuItem::separator()];
        items.extend((0..40).map(|i| MenuItem::new(format!("{i}")).enabled(i % 10 != 5)));
        items.push(MenuItem::separator());
        let mut menu = Menu::default();
        assert!(!menu.navigate(&mut ui, Step::Down) && !menu.scroll(&mut ui, 9.));
        menu.open(&mut ui, &items, (20., 20.), 120., window);
        let view = menu.view;
        assert_eq!((view.y, view.h), (0., 300.));
        let visible = |ui: &Ui, i: usize| {
            let r = ui.bounds(menu.items[i]).unwrap();
            r.y >= view.y && r.y + r.h <= view.y + view.h
        };
        let current = |ui: &Ui| menu.index(ui.focused().unwrap()).unwrap();
        let mut seen = std::collections::BTreeSet::new();
        for reverse in [false, true] {
            for _ in 0..36 {
                menu.step(&mut ui, reverse);
                assert!(visible(&ui, current(&ui)));
                seen.insert(current(&ui));
            }
        }
        assert_eq!(seen.len(), 36, "every enabled item");
        assert!(menu.navigate(&mut ui, Step::Last));
        assert!(current(&ui) == 40 && visible(&ui, 41));
        assert!(!menu.scroll(&mut ui, 50.), "already at the end");
        menu.step(&mut ui, false);
        assert!(current(&ui) == 1 && visible(&ui, 0), "wraps");
        menu.navigate(&mut ui, Step::PageDown);
        assert_eq!(current(&ui), 9);
        menu.navigate(&mut ui, Step::PageUp);
        assert_eq!(current(&ui), 1);

        // Items scrolled in with the wheel react to the pointer.
        assert!(menu.scroll(&mut ui, 600.));
        ui.input(Input::Move(50., 150.));
        ui.input(Input::Down);
        let chosen = menu.index(ui.input(Input::Up).activated.unwrap()).unwrap();
        assert!(chosen > 20 && visible(&ui, chosen));
        assert!(menu.scroll(&mut ui, -1e9) && !menu.scroll(&mut ui, -1.));
    }
    #[test]
    fn announces_checks_separators_and_positions() {
        use accesskit::{Role, Toggled};
        let mut ui = Ui::default();
        let items = [
            MenuItem::new("Wrap").checked(true),
            MenuItem::new("Grid").checked(false),
            MenuItem::separator(),
            MenuItem::new("Close"),
        ];
        let mut menu = Menu::default();
        let window = Rect::new(0., 0., 200., 300.);
        menu.open(&mut ui, &items, (0., 0.), 120., window);
        let tree = ui.semantics(Viewport::new(200, 300, 1.).unwrap(), "");
        let node = |id: Id| {
            let found = tree.nodes.iter().find(|n| n.0.0 == id.raw());
            &found.unwrap().1
        };
        let found: Vec<_> = menu.items.iter().map(|&id| node(id)).collect();
        let roles: Vec<_> = found.iter().map(|n| n.role()).collect();
        let check = Role::MenuItemCheckBox;
        assert_eq!(roles, [check, check, Role::Splitter, Role::MenuItem]);
        assert_eq!(found[0].toggled(), Some(Toggled::True));
        assert_eq!(found[1].toggled(), Some(Toggled::False));
        assert_eq!(found[3].position_in_set(), Some(2));
        let face = node(menu.face.unwrap());
        assert_eq!((face.role(), face.size_of_set()), (Role::Menu, Some(3)));
    }
}
