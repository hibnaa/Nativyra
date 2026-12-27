//! Keys and clicks of text fields.
use crate::{Edit, Id, Key, NamedKey, Press};
use std::time::{Duration, Instant};
use winit::keyboard::ModifiersState;

/// What a key does in a focused text field.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Action {
    /// Insert the text of the key.
    Type,
    Copy,
    Cut,
    Paste,
    /// Give up a composition, if there is one.
    Cancel,
    SelectAll,
    Undo,
    Redo,
    Left,
    Right,
    Home,
    End,
    WordLeft,
    WordRight,
    Backspace,
    Delete,
    BackspaceWord,
    DeleteWord,
    /// The rest is for fields with several lines.
    LineBreak,
    Up,
    Down,
    PageUp,
    PageDown,
    TextStart,
    TextEnd,
}
impl Action {
    /// None for a key that the field leaves to the application.
    pub(crate) fn new(
        key: &Key,
        modifiers: ModifiersState,
        mac: bool,
        lines: bool,
    ) -> Option<Self> {
        // Control and Alt together type characters on many keyboards.
        let control = modifiers.control_key() && !modifiers.alt_key();
        let command = if mac { modifiers.super_key() } else { control };
        let word = if mac { modifiers.alt_key() } else { control };
        let named = match key {
            Key::Named(named) => named,
            Key::Character(_) if !command => return Some(Self::Type),
            Key::Character(c) => {
                return Some(match c.to_lowercase().as_str() {
                    "a" => Self::SelectAll,
                    "c" => Self::Copy,
                    "x" => Self::Cut,
                    "v" => Self::Paste,
                    "z" if modifiers.shift_key() => Self::Redo,
                    "z" => Self::Undo,
                    "y" if !mac => Self::Redo,
                    _ => return None,
                });
            }
            _ => return None,
        };
        if lines && let Some(action) = Self::in_lines(*named, modifiers, mac) {
            return Some(action);
        }
        Some(match named {
            NamedKey::ArrowLeft if word => Self::WordLeft,
            NamedKey::ArrowRight if word => Self::WordRight,
            NamedKey::Backspace if word => Self::BackspaceWord,
            NamedKey::Delete if word => Self::DeleteWord,
            // Only on macOS, where words have a key of their own.
            NamedKey::ArrowLeft if command => Self::Home,
            NamedKey::ArrowRight if command => Self::End,
            _ if command => return None,
            NamedKey::ArrowLeft => Self::Left,
            NamedKey::ArrowRight => Self::Right,
            NamedKey::Home => Self::Home,
            NamedKey::End => Self::End,
            NamedKey::Backspace => Self::Backspace,
            NamedKey::Delete => Self::Delete,
            NamedKey::Escape => Self::Cancel,
            NamedKey::Space => Self::Type,
            _ => return None,
        })
    }
    /// Keys that only mean something with several lines.
    fn in_lines(key: NamedKey, modifiers: ModifiersState, mac: bool) -> Option<Self> {
        let (control, alt) = (modifiers.control_key(), modifiers.alt_key());
        let plain = !control && !modifiers.super_key() && (mac || !alt);
        let ends = if mac {
            modifiers.super_key()
        } else {
            control && !alt
        };
        Some(match key {
            NamedKey::ArrowUp if mac && ends => Self::TextStart,
            NamedKey::ArrowDown if mac && ends => Self::TextEnd,
            NamedKey::Home if !mac && ends => Self::TextStart,
            NamedKey::End if !mac && ends => Self::TextEnd,
            _ if !plain => return None,
            NamedKey::ArrowUp => Self::Up,
            NamedKey::ArrowDown => Self::Down,
            NamedKey::PageUp => Self::PageUp,
            NamedKey::PageDown => Self::PageDown,
            NamedKey::Enter if !alt => Self::LineBreak,
            _ => return None,
        })
    }
    /// The command for the Ui, except for text and the clipboard.
    pub(crate) fn edit(self) -> Option<Edit<'static>> {
        Some(match self {
            Self::Type | Self::Copy | Self::Cut | Self::Paste => return None,
            Self::Cancel => Edit::Cancel,
            Self::SelectAll => Edit::SelectAll,
            Self::Undo => Edit::Undo,
            Self::Redo => Edit::Redo,
            Self::Left => Edit::Left,
            Self::Right => Edit::Right,
            Self::Home => Edit::Home,
            Self::End => Edit::End,
            Self::WordLeft => Edit::WordLeft,
            Self::WordRight => Edit::WordRight,
            Self::Backspace => Edit::Backspace,
            Self::Delete => Edit::Delete,
            Self::BackspaceWord => Edit::BackspaceWord,
            Self::DeleteWord => Edit::DeleteWord,
            Self::LineBreak => Edit::Insert("\n"),
            Self::Up => Edit::Up,
            Self::Down => Edit::Down,
            Self::PageUp => Edit::PageUp,
            Self::PageDown => Edit::PageDown,
            Self::TextStart => Edit::TextStart,
            Self::TextEnd => Edit::TextEnd,
        })
    }
}

/// The meaning of a key for other controls, menus and dialogs. Shortcuts
/// belong to the application.
pub(crate) fn plain(key: &Key, modifiers: ModifiersState) -> Option<Press> {
    let (control, alt) = (modifiers.control_key(), modifiers.alt_key());
    // Control and Alt together type characters on many keyboards.
    let typed = matches!(key, Key::Character(_)) && control && alt;
    if (control || alt || modifiers.super_key()) && !typed {
        return None;
    }
    // The space bar and F2 have no meaning there.
    press(key).filter(|p| !matches!(p, Press::F2 | Press::Char(' ')))
}
/// The key as [`Table::key`](crate::Table::key) and
/// [`Ui::key`](crate::Ui::key) expect it, whatever modifiers are held.
pub fn press(key: &Key) -> Option<Press> {
    Some(match key {
        Key::Character(c) => Press::Char(c.chars().next()?),
        Key::Named(NamedKey::Space) => Press::Char(' '),
        Key::Named(NamedKey::F2) => Press::F2,
        Key::Named(NamedKey::ArrowUp) => Press::Up,
        Key::Named(NamedKey::ArrowDown) => Press::Down,
        Key::Named(NamedKey::ArrowLeft) => Press::Left,
        Key::Named(NamedKey::ArrowRight) => Press::Right,
        Key::Named(NamedKey::Home) => Press::Home,
        Key::Named(NamedKey::End) => Press::End,
        Key::Named(NamedKey::PageUp) => Press::PageUp,
        Key::Named(NamedKey::PageDown) => Press::PageDown,
        Key::Named(NamedKey::Enter) => Press::Enter,
        Key::Named(NamedKey::Escape) => Press::Escape,
        _ => return None,
    })
}

/// How close two presses must be to count together, in logical pixels.
#[derive(Clone, Copy)]
pub(crate) struct Limits {
    pub(crate) time: Duration,
    /// Largest distance in each direction.
    pub(crate) x: f32,
    pub(crate) y: f32,
}
impl Limits {
    /// The setting of the user where it is known. Fingers are less precise.
    pub(crate) fn system(touch: bool) -> Self {
        #[cfg(windows)]
        let limits = {
            let d = nativyra_platform::double_click();
            // The system describes a rectangle around the first press.
            Self {
                time: d.time,
                x: d.width as f32 / 2.,
                y: d.height as f32 / 2.,
            }
        };
        #[cfg(not(windows))]
        let limits = Self {
            time: Duration::from_millis(500),
            x: 4.,
            y: 4.,
        };
        let least = if touch { 20. } else { 0. };
        Self {
            x: limits.x.max(least),
            y: limits.y.max(least),
            ..limits
        }
    }
}
/// Counts presses in quick succession on one control.
#[derive(Default)]
pub(crate) struct Clicks {
    last: Option<(Instant, f32, f32, Id)>,
    count: u32,
}
impl Clicks {
    pub(crate) fn press(&mut self, now: Instant, x: f32, y: f32, id: Id, limits: Limits) -> u32 {
        let again = self.last.is_some_and(|(at, old_x, old_y, old)| {
            old == id
                && now.saturating_duration_since(at) <= limits.time
                && (x - old_x).abs() <= limits.x
                && (y - old_y).abs() <= limits.y
        });
        self.last = Some((now, x, y, id));
        self.count = if again {
            self.count.saturating_add(1)
        } else {
            1
        };
        self.count
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shortcuts_are_no_presses() {
        const NONE: ModifiersState = ModifiersState::empty();
        let (control, alt) = (ModifiersState::CONTROL, ModifiersState::ALT);
        let at = Key::Character("@".into());
        let down = Key::Named(NamedKey::ArrowDown);
        assert_eq!(plain(&at, NONE), Some(Press::Char('@')));
        assert_eq!(plain(&at, control | alt), Some(Press::Char('@')));
        assert_eq!(plain(&at, control), None);
        let space = Key::Named(NamedKey::Space);
        assert_eq!(plain(&space, NONE), None, "it activates controls");
        assert_eq!(press(&space), Some(Press::Char(' ')));
        assert_eq!(plain(&down, ModifiersState::SHIFT), Some(Press::Down));
        for held in [control, alt, control | alt, ModifiersState::SUPER] {
            assert_eq!(plain(&down, held), None);
        }
        assert_eq!(plain(&Key::Named(NamedKey::Tab), NONE), None);
    }
    use crate::{Style, Ui};

    #[test]
    fn keys_follow_the_conventions_of_each_system() {
        const NONE: ModifiersState = ModifiersState::empty();
        const SHIFT: ModifiersState = ModifiersState::SHIFT;
        const CTRL: ModifiersState = ModifiersState::CONTROL;
        const ALT: ModifiersState = ModifiersState::ALT;
        const CMD: ModifiersState = ModifiersState::SUPER;
        let char = |c: &str| Key::Character(c.into());
        let left = Key::Named(NamedKey::ArrowLeft);
        let back = Key::Named(NamedKey::Backspace);
        for (key, modifiers, pc, mac) in [
            (char("z"), NONE, Some(Action::Type), Some(Action::Type)),
            (char("z"), CTRL, Some(Action::Undo), Some(Action::Type)),
            (
                char("Z"),
                CTRL | SHIFT,
                Some(Action::Redo),
                Some(Action::Type),
            ),
            (char("y"), CTRL, Some(Action::Redo), Some(Action::Type)),
            (char("z"), CMD, Some(Action::Type), Some(Action::Undo)),
            (
                char("Z"),
                CMD | SHIFT,
                Some(Action::Type),
                Some(Action::Redo),
            ),
            (char("y"), CMD, Some(Action::Type), None),
            (char("s"), CTRL, None, Some(Action::Type)),
            // The euro sign on a German keyboard.
            (
                char("€"),
                CTRL | ALT,
                Some(Action::Type),
                Some(Action::Type),
            ),
            (left.clone(), NONE, Some(Action::Left), Some(Action::Left)),
            (
                left.clone(),
                CTRL,
                Some(Action::WordLeft),
                Some(Action::Left),
            ),
            (
                left.clone(),
                CTRL | SHIFT,
                Some(Action::WordLeft),
                Some(Action::Left),
            ),
            (
                left.clone(),
                ALT,
                Some(Action::Left),
                Some(Action::WordLeft),
            ),
            (left, CMD, Some(Action::Left), Some(Action::Home)),
            (
                back.clone(),
                CTRL,
                Some(Action::BackspaceWord),
                Some(Action::Backspace),
            ),
            (
                back.clone(),
                ALT,
                Some(Action::Backspace),
                Some(Action::BackspaceWord),
            ),
            (back, CMD, Some(Action::Backspace), None),
            (Key::Named(NamedKey::Home), CTRL, None, Some(Action::Home)),
            (Key::Named(NamedKey::Tab), NONE, None, None),
        ] {
            let actual = [false, true].map(|mac| Action::new(&key, modifiers, mac, false));
            assert_eq!(actual, [pc, mac], "{key:?} {modifiers:?}");
        }
    }

    #[test]
    fn several_lines_take_more_keys() {
        const NONE: ModifiersState = ModifiersState::empty();
        const SHIFT: ModifiersState = ModifiersState::SHIFT;
        const CTRL: ModifiersState = ModifiersState::CONTROL;
        const ALT: ModifiersState = ModifiersState::ALT;
        const CMD: ModifiersState = ModifiersState::SUPER;
        use Action::*;
        for (key, modifiers, pc, mac) in [
            (NamedKey::Enter, NONE, Some(LineBreak), Some(LineBreak)),
            (NamedKey::Enter, SHIFT, Some(LineBreak), Some(LineBreak)),
            (NamedKey::Enter, CTRL, None, None),
            (NamedKey::Enter, CMD, None, None),
            (NamedKey::Enter, ALT, None, None),
            (NamedKey::ArrowUp, SHIFT, Some(Action::Up), Some(Action::Up)),
            (NamedKey::ArrowUp, CTRL, None, None),
            (NamedKey::ArrowUp, ALT, None, Some(Action::Up)),
            (NamedKey::ArrowDown, CMD, None, Some(TextEnd)),
            (NamedKey::PageDown, NONE, Some(PageDown), Some(PageDown)),
            (NamedKey::Home, CTRL | SHIFT, Some(TextStart), Some(Home)),
            (NamedKey::End, NONE, Some(End), Some(End)),
            (NamedKey::Tab, NONE, None, None),
        ] {
            let key = Key::Named(key);
            let actual = [false, true].map(|mac| Action::new(&key, modifiers, mac, true));
            assert_eq!(actual, [pc, mac], "{key:?} {modifiers:?}");
        }
        for key in [NamedKey::Enter, NamedKey::ArrowUp, NamedKey::PageDown] {
            assert_eq!(Action::new(&Key::Named(key), NONE, false, false), None);
        }
    }

    #[test]
    fn only_near_presses_on_the_same_control_count_together() {
        let mut ui = Ui::default();
        let [a, b] = [(); 2].map(|()| ui.button("", Style::Normal));
        let limits = Limits {
            time: Duration::from_millis(500),
            x: 2.,
            y: 3.,
        };
        let start = Instant::now();
        let mut clicks = Clicks::default();
        for (ms, x, y, id, count) in [
            (0, 10., 10., a, 1),
            (500, 12., 13., a, 2),
            (900, 12., 13., a, 3),
            (901, 12., 13., b, 1),
            (1402, 12., 13., b, 1),
            (1403, 14.5, 13., b, 1),
            (1404, 14.5, 9., b, 1),
            (1405, 14.5, 9., b, 2),
        ] {
            let now = start + Duration::from_millis(ms);
            assert_eq!(clicks.press(now, x, y, id, limits), count, "{ms} ms");
        }
        assert!(Limits::system(false).time > Duration::ZERO);
        assert!(Limits::system(true).x >= 20.);
    }
}
