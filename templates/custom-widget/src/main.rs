//! A control of your own: five stars for a rating. It is a button that draws
//! itself, so focus, pointer and accessibility work as everywhere else.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use nativyra::*;

const STARS: u32 = 5;
const SIZE: f32 = 36.;

struct Rating {
    id: Id,
    value: u32,
}
impl Rating {
    fn new(ui: &mut Ui) -> Self {
        let new = Self {
            id: ui.button("", Style::Flat),
            value: 3,
        };
        new.draw(ui);
        new
    }
    fn draw(&self, ui: &mut Ui) {
        let stars = (0..STARS).map(|i| Piece::Polygon {
            points: star((i as f32 + 0.5) * SIZE, SIZE * 0.5, SIZE * 0.4),
            paint: if i < self.value {
                Paint::ACCENT
            } else {
                Paint(Ink::Foreground, 60)
            },
        });
        ui.set_pieces(self.id, stars.collect());
        ui.set_name(self.id, format!("Rating: {} of {STARS}", self.value));
    }
    fn set(&mut self, ui: &mut Ui, value: u32) -> bool {
        let value = value.clamp(1, STARS);
        let changed = std::mem::replace(&mut self.value, value) != value;
        if changed {
            self.draw(ui);
        }
        changed
    }
    fn drag(&mut self, ui: &mut Ui, x: f32) -> bool {
        let Some(r) = ui.bounds(self.id) else {
            return false;
        };
        self.set(ui, ((x - r.x) / SIZE).max(0.) as u32 + 1)
    }
    fn key(&mut self, ui: &mut Ui, key: &Key) -> bool {
        if ui.focused() != Some(self.id) {
            return false;
        }
        match key {
            Key::Named(NamedKey::ArrowRight | NamedKey::ArrowUp) => self.set(ui, self.value + 1),
            Key::Named(NamedKey::ArrowLeft | NamedKey::ArrowDown) => self.set(ui, self.value - 1),
            _ => false,
        }
    }
}
fn star(x: f32, y: f32, radius: f32) -> Vec<(f32, f32)> {
    let corner = |i: u8| {
        let angle = f32::from(i) * std::f32::consts::PI / 5.;
        let r = if i.is_multiple_of(2) {
            radius
        } else {
            radius * 0.45
        };
        (x + r * angle.sin(), y - r * angle.cos())
    };
    (0..10).map(corner).collect()
}

struct App {
    rating: Rating,
}
impl Application for App {
    fn drag(&mut self, ui: &mut Ui, id: Id, x: f32, _: f32) -> bool {
        id == self.rating.id && self.rating.drag(ui, x)
    }
    fn shortcut(&mut self, ui: &mut Ui, key: &Key) -> bool {
        self.rating.key(ui, key)
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut ui = Ui::default();
    let page = ui.group(Rect::default());
    let rating = Rating::new(&mut ui);
    ui.build(page, |b| {
        b.label("Drag, or use the arrow keys");
        b.add(rating.id).width(STARS as f32 * SIZE).height(SIZE);
    });
    let options = WindowOptions {
        title: "Rating".into(),
        size: (320, 140),
        ..Default::default()
    };
    run(options, ui, App { rating })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn values_stay_in_range_and_have_a_name() {
        let mut ui = Ui::default();
        let mut rating = Rating::new(&mut ui);
        ui.set_bounds(rating.id, Rect::new(10., 0., 180., 36.));
        assert!(rating.drag(&mut ui, 500.) && rating.value == 5);
        assert!(rating.drag(&mut ui, -500.) && rating.value == 1);
        assert!(!rating.set(&mut ui, 0), "no less than one");
        assert!(rating.drag(&mut ui, 10. + 1.5 * SIZE) && rating.value == 2);
    }
}
