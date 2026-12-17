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

impl Ui {
    pub fn set_tokens(&mut self, id: Id, tokens: Tokens) -> bool {
        if tokens.radius.is_some_and(|v| !v.is_finite() || v < 0.)
            || !self.controls.contains_key(&id)
        {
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
        let base = self.theme;
        if self.tokens.is_empty() {
            return Some(base);
        }
        let mut values = Tokens::default();
        for tokens in self
            .path(id)
            .filter_map(|ancestor| self.tokens.get(&ancestor))
        {
            values.foreground = values.foreground.or(tokens.foreground);
            values.surface = values.surface.or(tokens.surface);
            values.secondary = values.secondary.or(tokens.secondary);
            values.accent = values.accent.or(tokens.accent);
            values.on_accent = values.on_accent.or(tokens.on_accent);
            values.focus = values.focus.or(tokens.focus);
            values.radius = values.radius.or(tokens.radius);
        }
        Some(Theme {
            background: base.background,
            foreground: values.foreground.unwrap_or(base.foreground),
            surface: values.surface.unwrap_or(base.surface),
            secondary: values.secondary.unwrap_or(base.secondary),
            accent: values.accent.unwrap_or(base.accent),
            on_accent: values.on_accent.unwrap_or(base.on_accent),
            focus: values.focus.unwrap_or(base.focus),
            radius: values.radius.unwrap_or(base.radius),
        })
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
