use super::{Id, Theme, Ui};

/// Per-property overrides. The nearest declaration wins independently
/// for each value. The frame background belongs to the root theme.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Tokens {
    pub foreground: Option<u32>,
    pub surface: Option<u32>,
    pub secondary: Option<u32>,
    pub accent: Option<u32>,
    pub on_accent: Option<u32>,
    pub focus: Option<u32>,
    pub radius: Option<f32>,
}

impl Tokens {
    pub(super) fn over(&self, base: &Theme) -> Theme {
        Theme {
            background: base.background,
            foreground: self.foreground.unwrap_or(base.foreground),
            surface: self.surface.unwrap_or(base.surface),
            secondary: self.secondary.unwrap_or(base.secondary),
            accent: self.accent.unwrap_or(base.accent),
            on_accent: self.on_accent.unwrap_or(base.on_accent),
            focus: self.focus.unwrap_or(base.focus),
            radius: self.radius.unwrap_or(base.radius),
        }
    }
}
/// From 1 for equal colors to 21 for black on white, as in WCAG.
pub(super) fn contrast(a: u32, b: u32) -> f32 {
    let light = |color: u32| {
        let part = |shift: u32| {
            let v = (color >> shift & 255) as f32 / 255.;
            if v <= 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * part(16) + 0.7152 * part(8) + 0.0722 * part(0)
    };
    let (a, b) = (light(a) + 0.05, light(b) + 0.05);
    a.max(b) / a.min(b)
}

impl Ui {
    pub fn set_tokens(&mut self, id: Id, tokens: Tokens) -> bool {
        if tokens.radius.is_some_and(|v| !v.is_finite() || v < 0.) || self.slot(id).is_none() {
            return false;
        }
        if self.tokens.get(&id).copied().unwrap_or_default() == tokens {
            return false;
        }
        if tokens == Tokens::default() {
            self.tokens.remove(&id);
        } else {
            self.tokens.insert(id, tokens);
        }
        self.mark(id);
        true
    }
    pub fn theme_for(&self, id: Id) -> Option<Theme> {
        self.resolve(id.raw())?;
        let mut theme = self.theme;
        if !self.tokens.is_empty() {
            let path: Vec<Id> = self.path(id).collect();
            for tokens in path.iter().rev().filter_map(|id| self.tokens.get(id)) {
                theme = tokens.over(&theme);
            }
        }
        Some(theme)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Style, Text};
    use nativyra_core::{Rect, Viewport};
    #[test]
    fn nested_tokens_change_pixels_and_damage_only_the_group() {
        let mut u = Ui::default();
        let v = Viewport::new(100, 100, 1.).unwrap();
        let bounds = Rect::new(0., 0., 40., 40.);
        let group = u.group(bounds);
        let control = u.button("", Style::Normal);
        u.set_parent(control, Some(group));
        u.set_bounds(control, bounds);
        u.take_damage(v);
        u.set_tokens(
            group,
            Tokens {
                surface: Some(0x123456),
                radius: Some(10.),
                ..Default::default()
            },
        );
        u.set_tokens(
            control,
            Tokens {
                radius: Some(0.),
                ..Default::default()
            },
        );
        assert_eq!(u.take_damage(v), Some(bounds));
        let mut pixels = vec![0; 10000];
        u.scene(v, &mut Text::default())
            .paint(&mut pixels, v.bounds())
            .unwrap();
        assert_eq!(pixels[0], 0x123456);
        assert_eq!(pixels[40], u.theme.background);
        u.set_tokens(control, Tokens::default());
        assert_eq!(u.theme_for(control).unwrap().radius, 10.);
        u.remove(group);
        assert!(u.tokens.is_empty());
    }
}
