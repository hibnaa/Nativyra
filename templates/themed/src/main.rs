//! Own colors from a file. While developing, the window follows changes of
//! that file. A release build contains the file and never looks for it.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use nativyra::*;

/// Lines of `name = value`, on top of the dark theme.
fn parse(text: &str) -> Result<Theme, String> {
    let mut theme = Theme::DARK;
    for line in text.lines().map(str::trim) {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let wrong = || format!("not understood: {line}");
        let (name, value) = line.split_once('=').ok_or_else(wrong)?;
        let (name, value) = (name.trim(), value.trim());
        if name == "radius" {
            let radius: f32 = value.parse().map_err(|_| wrong())?;
            theme.radius = if (0. ..=100.).contains(&radius) {
                radius
            } else {
                return Err(wrong());
            };
            continue;
        }
        let color = match name {
            "background" => &mut theme.background,
            "foreground" => &mut theme.foreground,
            "surface" => &mut theme.surface,
            "secondary" => &mut theme.secondary,
            "accent" => &mut theme.accent,
            "on_accent" => &mut theme.on_accent,
            "focus" => &mut theme.focus,
            _ => return Err(wrong()),
        };
        *color = match u32::from_str_radix(value, 16) {
            Ok(value) if value <= 0xffffff => value,
            _ => return Err(wrong()),
        };
    }
    Ok(theme)
}

/// Looks at the file twice a second. Debug builds only.
#[cfg(debug_assertions)]
#[derive(Default)]
struct Reload {
    timer: Option<Timer>,
    seen: Option<std::time::SystemTime>,
}
#[cfg(debug_assertions)]
impl Reload {
    const PATH: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/theme.txt");
    fn start(&mut self, window: &Window) {
        self.timer = Some(window.every(std::time::Duration::from_millis(500)));
    }
    fn changed(&mut self) -> Option<String> {
        let time = std::fs::metadata(Self::PATH).ok()?.modified().ok()?;
        if self.seen.replace(time) == Some(time) {
            return None;
        }
        std::fs::read_to_string(Self::PATH).ok()
    }
}

struct App {
    status: Id,
    #[cfg(debug_assertions)]
    reload: Reload,
}
impl App {
    fn new(ui: &mut Ui) -> Self {
        let page = ui.group(Rect::default());
        ui.build(page, |b| {
            b.heading("Own colors");
            b.slider("Volume", 0. ..=100., 1., 60.);
            b.switch("Notifications", true);
            b.row(|b| {
                b.button("Normal");
                b.button("Accent").accent();
            });
            Self {
                status: b.label("Change theme.txt and save it").id(),
                #[cfg(debug_assertions)]
                reload: Reload::default(),
            }
        })
    }
    fn apply(&self, ui: &mut Ui, text: &str) {
        match parse(text) {
            Ok(theme) => {
                ui.theme = theme;
                ui.set_text(self.status, "Theme loaded");
            }
            // The last good theme stays.
            Err(e) => {
                ui.set_text(self.status, &e);
            }
        }
    }
}
impl Application for App {
    fn attached(&mut self, ui: &mut Ui, _window: Window) {
        self.apply(ui, include_str!("../theme.txt"));
        #[cfg(debug_assertions)]
        self.reload.start(&_window);
    }
    #[cfg(debug_assertions)]
    fn event(&mut self, ui: &mut Ui, event: Event) -> bool {
        let Event::Timer(timer) = event else {
            return false;
        };
        if self.reload.timer != Some(timer) {
            return false;
        }
        let text = self.reload.changed();
        if let Some(text) = &text {
            self.apply(ui, text);
        }
        text.is_some()
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut ui = Ui::default();
    let app = App::new(&mut ui);
    let options = WindowOptions {
        title: "Themed".into(),
        size: (420, 300),
        ..Default::default()
    };
    run(options, ui, app)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mistakes_are_reported() {
        assert!(parse(include_str!("../theme.txt")).is_ok());
        assert_eq!(parse("accent = 00ff00").unwrap().accent, 0x00ff00);
        for wrong in ["accent", "accent = green", "color = 000000", "radius = -1"] {
            assert!(parse(wrong).is_err(), "{wrong}");
        }
    }
}
