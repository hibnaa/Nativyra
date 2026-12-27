//! Four-function desktop calculator with immediate execution.
use nativyra::*;
use rust_decimal::Decimal;

#[derive(Default)]
struct Model {
    entry: String,
    pending: Option<(Decimal, char)>,
    replace: bool,
    error: bool,
    history: String,
}
impl Model {
    fn display(&self) -> String {
        if self.error {
            "Hata".into()
        } else if self.entry.is_empty() {
            "0".into()
        } else {
            self.entry.replace('.', ",")
        }
    }
    fn press(&mut self, k: char) {
        if k == 'C' || self.error {
            *self = Self::default();
            if !k.is_ascii_digit() && k != '.' {
                return;
            }
        }
        if k.is_ascii_digit() || k == '.' {
            if self.replace {
                self.entry.clear();
                self.replace = false;
                if self.pending.is_none() {
                    self.history.clear()
                }
            }
            if self.entry.len() >= 16 {
                return;
            }
            if k == '.' {
                if self.entry.contains('.') {
                    return;
                }
                if self.entry.is_empty() {
                    self.entry.push('0')
                }
            } else if self.entry == "0" || self.entry == "-0" {
                self.entry.pop();
            }
            self.entry.push(k);
            return;
        }
        if k == '⌫' {
            if !self.replace {
                self.entry.pop();
                if self.entry == "-" {
                    self.entry.clear()
                }
            }
            return;
        }
        if k == '±' {
            if self.replace && self.pending.is_some() {
                self.entry.clear()
            }
            self.replace = false;
            if self.entry.starts_with('-') {
                self.entry.remove(0);
            } else {
                if self.entry.is_empty() {
                    self.entry.push('0')
                }
                self.entry.insert(0, '-')
            }
            return;
        }
        if !matches!(k, '+' | '−' | '×' | '÷' | '=' | '%') {
            return;
        }
        let mut value = if self.entry.is_empty() {
            Decimal::ZERO
        } else {
            let Ok(v) = self.entry.parse::<Decimal>() else {
                self.error = true;
                return;
            };
            v
        };
        if k == '%' {
            if let Some(v) = value.checked_div(Decimal::ONE_HUNDRED) {
                self.entry = v.normalize().to_string();
                self.replace = false;
            } else {
                self.error = true
            }
            return;
        }
        if let Some((left, op)) = self.pending.take()
            && (!self.replace || k == '=')
        {
            self.history = format!("{left} {op} {value} =").replace('.', ",");
            let result = match op {
                '+' => left.checked_add(value),
                '−' => left.checked_sub(value),
                '×' => left.checked_mul(value),
                '÷' => left.checked_div(value),
                _ => None,
            };
            let Some(result) = result else {
                self.error = true;
                return;
            };
            value = result.normalize();
        }
        if k != '=' {
            self.pending = Some((value, k));
            self.history = format!("{value} {k}").replace('.', ",");
        }
        self.entry = value.to_string();
        self.replace = true;
    }
}

struct Calculator {
    model: Model,
    stack: Stack,
    history: Id,
    result: Id,
    display: [TextSignal; 2],
    keys: Vec<(Id, char)>,
    theme: Id,
    palette: usize,
}
impl Calculator {
    fn new(ui: &mut Ui) -> Self {
        let theme = ui.button("◐", Style::Secondary);
        ui.set_name(theme, "Tema değiştir");
        let history = ui.label("", 17., Align::End);
        let result = ui.label("0", 50., Align::End);
        ui.set_live(result, true);
        // Cutting off digits would show a wrong number.
        ui.set_overflow(result, Overflow::Fit { minimum: 12. });
        let display = [ui.text_signal(""), ui.text_signal("0")];
        ui.bind_text(history, display[0]);
        ui.bind_text(result, display[1]);
        let mut keys = Vec::new();
        for c in "C⌫%÷789×456−123+±0.=".chars() {
            let style = match c {
                '=' => Style::Accent,
                '0'..='9' | '.' | '±' => Style::Normal,
                _ => Style::Secondary,
            };
            let id = ui.button(if c == '.' { ",".into() } else { c.to_string() }, style);
            let name = match c {
                'C' => "Temizle",
                '⌫' => "Geri sil",
                '%' => "Yüzde",
                '÷' => "Böl",
                '×' => "Çarp",
                '−' => "Çıkar",
                '+' => "Topla",
                '±' => "İşaret değiştir",
                '.' => "Virgül",
                '=' => "Eşittir",
                _ => "",
            };
            if !name.is_empty() {
                ui.set_name(id, name)
            }
            keys.push((id, c));
        }
        Self {
            model: Model::default(),
            stack: Stack::default(),
            history,
            result,
            display,
            keys,
            theme,
            palette: 0,
        }
    }
    fn press(&mut self, ui: &mut Ui, k: char) {
        self.model.press(k);
        ui.publish([
            (self.display[0], self.model.history.as_str()),
            (self.display[1], self.model.display().as_str()),
        ])
        .expect("calculator owns both signals");
    }
}
impl Application for Calculator {
    fn layout(&mut self, ui: &mut Ui, bounds: Rect) {
        let b = bounds.inset((bounds.w * 0.055).clamp(8., 28.));
        let rows = self.stack.arrange(
            b,
            Axis::Vertical,
            10.,
            &[
                Track::new(36., 42., 0.2).unwrap(),
                Track::new(52., 100., 0.4).unwrap(),
                Track::new(150., f32::INFINITY, 2.).unwrap(),
            ],
        );
        let top = rows[0];
        ui.set_bounds(self.theme, Rect::new(top.x, top.y, top.h, top.h));
        ui.set_bounds(
            self.history,
            Rect::new(top.x + top.h + 8., top.y, top.w - top.h - 8., top.h),
        );
        ui.set_bounds(self.result, rows[1]);
        if let Some(grid) = Grid::new(rows[2], 4, 5, 10.) {
            for (i, (id, _)) in self.keys.iter().enumerate() {
                ui.set_bounds(*id, grid.cell(i as u64).unwrap())
            }
        }
    }
    fn activate(&mut self, ui: &mut Ui, id: Id) {
        if id == self.theme {
            self.palette = (self.palette + 1) % 3;
            ui.theme = [Theme::DARK, Theme::LIGHT, Theme::CONTRAST][self.palette];
        } else if let Some(&(_, k)) = self.keys.iter().find(|(key, _)| *key == id) {
            self.press(ui, k)
        }
    }
    fn shortcut(&mut self, ui: &mut Ui, key: &Key) -> bool {
        let k = match key {
            Key::Named(NamedKey::Enter) => '=',
            Key::Named(NamedKey::Escape | NamedKey::Delete) => 'C',
            Key::Named(NamedKey::Backspace) => '⌫',
            Key::Character(s) => match s.as_str() {
                "*" => "×",
                "/" => "÷",
                "-" => "−",
                "," => ".",
                "c" => "C",
                s => s,
            }
            .chars()
            .next()
            .unwrap_or_default(),
            _ => return false,
        };
        if !self.keys.iter().any(|(_, c)| *c == k) {
            return false;
        }
        self.press(ui, k);
        true
    }
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut ui = Ui::default();
    let app = Calculator::new(&mut ui);
    run(
        WindowOptions {
            title: "Nativyra · Hesap Makinesi".into(),
            size: (380, 560),
            minimum: (264, 360),
            software: std::env::args().any(|arg| arg == "--cpu"),
            ..Default::default()
        },
        ui,
        app,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    fn evaluate(keys: &str) -> String {
        let mut model = Model::default();
        for k in keys.chars() {
            model.press(k)
        }
        model.display()
    }
    #[test]
    fn decimal_and_chains() {
        assert_eq!(evaluate("0.1+0.2="), "0,3");
        assert_eq!(evaluate("12+3×4="), "60");
        assert_eq!(evaluate("12+÷4="), "3");
        assert_eq!(evaluate("9±+3="), "-6");
        assert_eq!(evaluate("25%×8="), "2");
        assert_eq!(evaluate("9÷0="), "Hata");
        assert_eq!(evaluate("9÷0=3⌫4"), "4");
    }
    #[test]
    fn click_and_shortcut_update_live_label() {
        let mut ui = Ui::default();
        let mut app = Calculator::new(&mut ui);
        let v = Viewport::new(475, 700, 1.25).unwrap();
        app.layout(&mut ui, v.bounds());
        let node = &ui.semantics(v, "Calc").nodes[7].1;
        assert_eq!(node.label(), Some("7"));
        let b = node.bounds().unwrap();
        ui.input(Input::Move(
            (b.x0 as f32 + 5.) / v.scale(),
            (b.y0 as f32 + 5.) / v.scale(),
        ));
        ui.input(Input::Down);
        let id = ui.input(Input::Up).activated.unwrap();
        app.activate(&mut ui, id);
        for s in ["*", "6", "="] {
            assert!(app.shortcut(&mut ui, &Key::Character(s.into())))
        }
        assert_eq!(ui.semantics(v, "Calc").nodes[2].1.value(), Some("42"));
    }
}
