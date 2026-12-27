//! Pop-up menu for context menus and drop-down choices. While open it owns
//! all input. Arrow keys map to [`Menu::step`], Escape and presses outside to
//! [`Menu::close`].
use super::*;

#[derive(Clone, Debug, Default)]
pub struct MenuItem {
    pub label: String,
    /// Shown right-aligned, for example `Ctrl+C`.
    pub hint: String,
    pub disabled: bool,
    pub checked: bool,
}
impl MenuItem {
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            ..Default::default()
        }
    }
    pub fn hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = hint.into();
        self
    }
    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = checked;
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
    items: Vec<Id>,
    previous: Option<Id>,
}
const ROW: f32 = 30.;
const PAD: f32 = 5.;
impl Menu {
    pub fn is_open(&self) -> bool {
        self.panel.is_some()
    }
    /// Show at `at`, moved so that it stays within `window`.
    pub fn open(
        &mut self,
        ui: &mut Ui,
        items: &[MenuItem],
        at: (f32, f32),
        width: f32,
        window: Rect,
    ) {
        self.close(ui);
        self.previous = ui.focused();
        let h = (items.len() as f32 * ROW + 2. * PAD).min(window.h);
        let w = width.min(window.w);
        let x = at.0.min(window.x + window.w - w).max(window.x);
        let y = at.1.min(window.y + window.h - h).max(window.y);
        let radius = ui.theme.radius.min(8.);
        let border = ui.panel(Rect::new(x, y, w, h), Paint(Ink::Foreground, 60), radius);
        let r = Rect::new(x + 1., y + 1., w - 2., h - 2.);
        let face = ui.panel(r, Paint(Ink::Surface, 255), radius - 1.);
        ui.set_parent(face, Some(border));
        for (i, item) in items.iter().enumerate() {
            let id = ui.button(item.label.as_str(), Style::Flat);
            ui.set_parent(id, Some(face));
            ui.set_kind(id, Kind::MenuItem);
            let row = Rect::new(x + PAD, y + PAD + i as f32 * ROW, w - 2. * PAD, ROW);
            ui.set_bounds(id, row);
            let mut pieces = vec![Piece::text(
                Rect::new(28., 0., row.w - 36., ROW),
                item.label.as_str(),
                14.,
                Paint::TEXT,
            )];
            if !item.hint.is_empty() {
                let hint = Rect::new(28., 0., row.w - 38., ROW);
                let hint = Piece::text(hint, item.hint.as_str(), 12., Paint::MUTED);
                pieces.push(hint.aligned(Align::End));
            }
            if item.checked {
                let dot = Rect::new(11., ROW * 0.5 - 3.5, 7., 7.);
                pieces.push(Piece::fill(dot, 3.5, Paint::ACCENT));
                ui.set_kind(id, Kind::Toggle(true));
            }
            ui.set_pieces(id, pieces);
            ui.set_enabled(id, !item.disabled);
            self.items.push(id);
        }
        self.panel = Some(border);
        ui.set_modal(Some(border));
    }
    /// Index of an activated item. The menu stays open until closed.
    pub fn index(&self, id: Id) -> Option<usize> {
        self.items.iter().position(|&i| i == id)
    }
    pub fn step(&self, ui: &mut Ui, reverse: bool) {
        if self.is_open() {
            ui.input(Input::Tab { reverse });
        }
    }
    /// Returns false when no menu was open. Restores the previous focus.
    pub fn close(&mut self, ui: &mut Ui) -> bool {
        let Some(panel) = self.panel.take() else {
            return false;
        };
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
}
