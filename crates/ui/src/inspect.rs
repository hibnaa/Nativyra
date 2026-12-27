//! What development tools show about controls. Behind the feature `inspect`.
use super::*;

/// Repainted controls that are remembered until somebody asks.
const TRACE: usize = 16;

/// Why pixels were out of date, since the last question.
#[derive(Default)]
pub(super) struct Trace(Vec<Id>);
impl Trace {
    pub fn add(&mut self, id: Id) {
        if self.0.len() < TRACE && !self.0.contains(&id) {
            self.0.push(id);
        }
    }
}

/// A control as it is at the moment, see [`Ui::inspect`].
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct Inspection {
    pub id: Id,
    /// What it is, such as `Button` or `Slider`.
    pub kind: String,
    /// Text on it, or its accessible name.
    pub text: String,
    /// Logical pixels of the window.
    pub bounds: Rect,
    /// The part that its ancestors do not cut off.
    pub visible: Option<Rect>,
    /// None when the application places it.
    pub layout: Option<Layout>,
    /// Theme that applies here, with all tokens of ancestors.
    pub theme: Theme,
    /// Height of its text in logical pixels.
    pub font: f32,
    /// It and all its ancestors are enabled.
    pub enabled: bool,
    pub focused: bool,
    pub hovered: bool,
    pub pressed: bool,
    /// Takes input.
    pub target: bool,
    /// Shapes of its own drawing.
    pub pieces: usize,
    pub children: usize,
    /// Number of ancestors.
    pub depth: usize,
}

impl Ui {
    pub fn inspect(&self, id: Id) -> Option<Inspection> {
        let slot = self.slot(id)?;
        let (node, c) = (self.controls.node(slot), self.controls.content(slot));
        let mut path: Vec<_> = self.controls.path(slot).collect();
        path.reverse();
        let (mut theme, mut enabled) = (self.theme, true);
        let mut visible = Some(node.rect).filter(|r| r.valid());
        for &above in &path {
            let node = self.controls.node(above);
            if let Some(tokens) = self.tokens.get(&node.id) {
                theme = tokens.over(&theme);
            }
            enabled &= node.enabled;
            visible = visible.and_then(|r| r.intersect(node.rect));
        }
        Some(Inspection {
            id,
            kind: kind(node, c),
            text: match (&c.name, &c.editor) {
                (Some(name), _) => name.clone(),
                // It may be a password.
                (None, Some(_)) => String::new(),
                (None, None) => c.text.clone(),
            },
            bounds: node.rect,
            visible,
            layout: self.layout_of(id),
            theme,
            font: self.font(c),
            enabled,
            focused: self.focus == Some(id),
            hovered: self.hover == Some(id),
            pressed: self.pressed == Some(id),
            target: node.target,
            pieces: c.pieces.len(),
            children: self.controls.children(slot).len(),
            depth: path.len() - 1,
        })
    }
    /// The topmost control at a place, whether it takes input or not.
    pub fn inspect_at(&self, x: f32, y: f32) -> Option<Id> {
        let mut top: Option<(Key, Id)> = None;
        self.controls.walk(ROOT, (), |_, node, ()| {
            if !node.rect.contains(x, y) {
                return None;
            }
            if top.is_none_or(|(key, _)| key < node.key) {
                top = Some((node.key, node.id));
            }
            Some(())
        });
        top.map(|(_, id)| id)
    }
    /// All controls with their depth, parents before their children.
    pub fn inspect_tree(&self) -> Vec<(usize, Id)> {
        let mut all = Vec::with_capacity(self.controls.len());
        self.controls.walk(ROOT, 0, |_, node, depth| {
            all.push((depth, node.id));
            Some(depth + 1)
        });
        all
    }
    /// Controls that asked to be repainted since the last call, at most 16.
    pub fn take_repainted(&mut self) -> Vec<Id> {
        std::mem::take(&mut self.trace.0)
    }
}

fn kind(node: &Entry, c: &Control) -> String {
    use widget::Widget;
    let name = match c.widget.as_deref() {
        Some(Widget::Check(_)) => "CheckBox",
        Some(Widget::Switch(_)) => "Switch",
        Some(Widget::Item { tab: true }) => "Tab",
        Some(Widget::Item { tab: false }) => "RadioButton",
        Some(Widget::Choices { tabs: true, .. }) => "Tabs",
        Some(Widget::Choices { tabs: false, .. }) => "RadioGroup",
        Some(Widget::Slider(_)) => "Slider",
        Some(Widget::Number { .. }) => "NumberField",
        Some(Widget::Combo { .. }) => "ComboBox",
        Some(Widget::Link) => "Link",
        Some(Widget::Picture { .. }) => "Image",
        Some(Widget::Progress(_)) => "Progress",
        Some(Widget::Splitter { .. }) => "Splitter",
        Some(Widget::Tree(_)) => "TreeView",
        Some(Widget::Rows { .. }) => "TableRows",
        Some(Widget::Branch { .. }) => "TreeRow",
        None => match c.kind {
            Some(kind) => {
                let name = format!("{kind:?}");
                let end = name.find(|c: char| !c.is_alphanumeric());
                return name[..end.unwrap_or(name.len())].to_owned();
            }
            None if c.scroller.is_some() => "ScrollArea",
            None if c.editor.is_some() => "TextField",
            None if c.button.is_some() => "Button",
            None if c.panel.is_some() => "Panel",
            None if node.group => "Group",
            None => "Label",
        },
    };
    name.to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn controls_tell_what_they_are() {
        let mut u = Ui::default();
        let page = u.group(Rect::new(0., 0., 100., 100.));
        let button = u.button("Save", Style::Accent);
        let secret = u.text_input("hunter2").unwrap();
        for (id, y) in [(button, 80.), (secret, 0.)] {
            u.set_parent(id, Some(page));
            u.set_bounds(id, Rect::new(10., y, 50., 40.));
        }
        u.set_enabled(page, false);
        let v = Viewport::new(200, 200, 1.).unwrap();
        u.take_damage(v);
        u.take_repainted();
        let found = u.inspect(button).unwrap();
        assert_eq!((&*found.kind, &*found.text), ("Button", "Save"));
        assert_eq!(found.visible, Some(Rect::new(10., 80., 50., 20.)));
        assert!(!found.enabled && found.target && found.depth == 1);
        assert_eq!(u.inspect(secret).unwrap().text, "", "what was entered");
        assert_eq!(u.inspect(page).unwrap().children, 2);
        assert_eq!(u.inspect_at(20., 90.), Some(button));
        assert_eq!(u.inspect_at(90., 90.), Some(page));
        assert_eq!(u.inspect_at(150., 90.), None);
        assert_eq!(u.inspect_tree(), [(0, page), (1, button), (1, secret)]);
        u.set_text(button, "Store");
        u.set_text(button, "Keep");
        assert_eq!(u.take_repainted(), [button]);
        assert!(u.take_repainted().is_empty());
        u.remove(button);
        assert!(u.inspect(button).is_none());
    }
}
