//! Shows what a window consists of and what its frames cost, on top of it.
//!
//! It is drawn after the interface and is no part of it, so neither layout
//! nor focus nor accessibility change while it is open.
use crate::{Id, Key, NamedKey, Rect, Scene, Text, Ui, Viewport};
use nativyra_ui::{Inspection, Layout, Length};
use std::{collections::VecDeque, time::Duration};

const SIZE: f32 = 12.;
const LINE: f32 = 17.;
const WIDTH: f32 = 380.;
const PAD: f32 = 10.;
/// Lines of the tree around the chosen control.
const TREE: usize = 13;
const FRAMES: usize = 120;

const PICKED: [u8; 4] = [255, 90, 160, 255];
const PAPER: [u8; 4] = [12, 14, 20, 235];
const INK: [u8; 4] = [235, 238, 245, 255];
const FAINT: [u8; 4] = [150, 158, 175, 255];

/// Cost of one frame, measured by the window.
#[derive(Clone, Copy, Default)]
pub(crate) struct Cost {
    pub layout: Duration,
    pub scene: Duration,
    /// Painting on the CPU, or handing over to the GPU and waiting for it.
    pub present: Duration,
}
impl Cost {
    fn total(&self) -> Duration {
        self.layout + self.scene + self.present
    }
}
/// What only the window knows.
pub(crate) struct Facts {
    pub renderer: &'static str,
    /// Memory for images on the graphics device.
    pub atlas: u64,
    /// Share of the window that had to be painted again.
    pub damage: f32,
    pub regions: usize,
}

#[derive(Default)]
pub(crate) struct Inspector {
    open: bool,
    /// It was closed, but the window still shows it.
    left: bool,
    /// Chosen with the keyboard, instead of what is below the pointer.
    fixed: Option<Id>,
    seen: Option<Id>,
    costs: VecDeque<Cost>,
}
impl Inspector {
    pub fn is_open(&self) -> bool {
        self.open
    }
    /// Whether this frame has to replace the whole window.
    pub fn covers(&mut self) -> bool {
        self.open || std::mem::take(&mut self.left)
    }
    pub fn record(&mut self, cost: Cost) {
        self.costs.truncate(FRAMES - 1);
        self.costs.push_front(cost);
    }
    /// Shortcuts with Ctrl and Shift: I opens and closes, P holds on to the
    /// control below the pointer, and arrows go through the tree.
    pub fn key(&mut self, ui: &Ui, key: &Key) -> bool {
        let letter = |c: &str| matches!(key, Key::Character(k) if k.eq_ignore_ascii_case(c));
        if letter("i") {
            *self = Self {
                open: !self.open,
                left: self.open,
                ..Self::default()
            };
            return true;
        }
        if !self.open {
            return false;
        }
        if letter("p") {
            self.fixed = if self.fixed.is_some() {
                None
            } else {
                self.seen
            };
            return true;
        }
        let tree = ui.inspect_tree();
        let arrows = [
            NamedKey::ArrowLeft,
            NamedKey::ArrowRight,
            NamedKey::ArrowUp,
            NamedKey::ArrowDown,
        ];
        let arrow = matches!(key, Key::Named(key) if arrows.contains(key));
        let Some(from) = self.fixed.or(self.seen) else {
            // Nothing is below the pointer, so begin at the top.
            self.fixed = tree.first().filter(|_| arrow).map(|t| t.1);
            return self.fixed.is_some();
        };
        let Some(at) = tree.iter().position(|t| t.1 == from) else {
            return false;
        };
        let depth = tree[at].0;
        let inside = |t: &&(usize, Id)| t.0 >= depth;
        let next = match key {
            Key::Named(NamedKey::ArrowLeft) => ui.path(from).nth(1),
            Key::Named(NamedKey::ArrowRight) => {
                tree.get(at + 1).filter(|t| t.0 > depth).map(|t| t.1)
            }
            Key::Named(NamedKey::ArrowDown) => tree[at + 1..]
                .iter()
                .take_while(inside)
                .find(|t| t.0 == depth)
                .map(|t| t.1),
            Key::Named(NamedKey::ArrowUp) => tree[..at]
                .iter()
                .rev()
                .take_while(inside)
                .find(|t| t.0 == depth)
                .map(|t| t.1),
            _ => return false,
        };
        self.fixed = next.or(Some(from));
        true
    }
    pub fn draw(
        &mut self,
        ui: &mut Ui,
        text: &mut Text,
        scene: &mut Scene,
        v: Viewport,
        pointer: Option<(f32, f32)>,
        facts: &Facts,
    ) {
        let below = pointer.and_then(|(x, y)| ui.inspect_at(x, y));
        self.fixed = self.fixed.filter(|&id| ui.bounds(id).is_some());
        self.seen = self.fixed.or(below);
        let shapes = scene.shapes();
        let picked = self.seen.and_then(|id| ui.inspect(id));
        let mut lines = self.frames(ui, text, shapes, facts);
        if let Some(p) = &picked {
            lines.push((String::new(), INK));
            lines.extend(describe(p).into_iter().map(|line| (line, INK)));
            lines.push((String::new(), INK));
            lines.extend(tree(ui, p.id));
        }
        let (s, all) = (v.scale(), scene.bounds());
        if let Some(p) = &picked {
            let r = p.bounds.scale(s);
            let mut tint = PICKED;
            tint[3] = 40;
            scene.fill_clipped(r, 0., tint, all);
            scene.border(r, 0., (2. * s).round(), PICKED, all);
        }
        // Beside what is looked at.
        let window = v.bounds();
        let width = WIDTH.min(window.w);
        let height = (lines.len() as f32 * LINE + 2. * PAD).min(window.h);
        let center = picked.map_or(0., |p| p.bounds.x + p.bounds.w * 0.5);
        let x = if center < window.w * 0.5 {
            window.w - width
        } else {
            0.
        };
        let panel = Rect::new(x, 0., width, height).scale(s);
        scene.fill_clipped(panel, 0., PAPER, all);
        for (i, (line, color)) in (0u16..).zip(&lines) {
            let y = PAD + f32::from(i) * LINE;
            let room = (width - 2. * PAD) * s;
            if let Some(image) = text.elided_label(line, SIZE * s, *color, room) {
                scene.blit((x + PAD) * s, y * s, image, panel);
            }
        }
    }
    fn frames(
        &self,
        ui: &mut Ui,
        text: &Text,
        shapes: usize,
        facts: &Facts,
    ) -> Vec<(String, [u8; 4])> {
        let ms = |d: Duration| d.as_secs_f64() * 1e3;
        let last = self.costs.front().copied().unwrap_or_default();
        let mut totals: Vec<_> = self.costs.iter().map(Cost::total).collect();
        totals.sort_unstable();
        let at = |q: usize| {
            ms(totals
                .get(totals.len() * q / 100)
                .copied()
                .unwrap_or_default())
        };
        let causes: Vec<_> = (ui.take_repainted().into_iter())
            .filter_map(|id| ui.inspect(id))
            .map(|c| format!("{} {}", c.kind, c.id.raw()))
            .collect();
        let causes = if causes.is_empty() {
            "none".to_owned()
        } else {
            causes.join(", ")
        };
        let mib = |bytes: u64| bytes as f64 / (1024. * 1024.);
        let line = |s: String| (s, INK);
        vec![
            line(format!(
                "{}   layout {:.2}   scene {:.2}   present {:.2} ms",
                facts.renderer,
                ms(last.layout),
                ms(last.scene),
                ms(last.present),
            )),
            line(format!(
                "Last {} frames: median {:.2}, P95 {:.2}, longest {:.2} ms",
                totals.len(),
                at(50),
                at(95),
                ms(totals.last().copied().unwrap_or_default()),
            )),
            line(format!(
                "{shapes} shapes, repainted {:.0} % ({} regions)",
                facts.damage * 100.,
                facts.regions
            )),
            line(format!(
                "Text images {:.2} MiB, on the GPU {:.2} MiB",
                mib(text.cached_bytes() as u64),
                mib(facts.atlas)
            )),
            (format!("Repainted by {causes}"), FAINT),
            (
                "Ctrl+Shift  I: close  P: hold  Arrows: go through the tree".to_owned(),
                FAINT,
            ),
        ]
    }
}

fn length(l: Length) -> String {
    match format!("{l:?}") {
        s if s == "Auto" => "auto".to_owned(),
        s => s,
    }
}
fn place(l: &Layout) -> String {
    let p = l.padding;
    format!(
        "{:?} {} x {}, gap {} {}, padding {} {} {} {}, grow {}, shrink {}",
        l.display,
        length(l.width),
        length(l.height),
        l.gap.0,
        l.gap.1,
        p.start,
        p.top,
        p.end,
        p.bottom,
        l.grow,
        l.shrink
    )
}
fn describe(p: &Inspection) -> Vec<String> {
    let r = p.bounds;
    let size = |r: Rect| format!("{:.1} x {:.1} at {:.1}, {:.1}", r.w, r.h, r.x, r.y);
    let states = [
        (p.focused, "focused"),
        (p.hovered, "hovered"),
        (p.pressed, "pressed"),
        (!p.enabled, "disabled"),
        (p.target, "takes input"),
    ];
    let states: Vec<_> = states.iter().filter(|s| s.0).map(|s| s.1).collect();
    let t = &p.theme;
    vec![
        format!("{} {}  \"{}\"", p.kind, p.id.raw(), p.text),
        size(r),
        match p.visible {
            Some(part) if part == r => "Completely visible inside its parents".to_owned(),
            Some(part) => format!("Visible: {}", size(part)),
            None => "Not visible".to_owned(),
        },
        match &p.layout {
            Some(l) => format!("Layout {}", place(l)),
            None => "Placed by the application".to_owned(),
        },
        format!(
            "Text {:.1}, background {:06x}, foreground {:06x}, accent {:06x}, radius {}",
            p.font, t.background, t.foreground, t.accent, t.radius
        ),
        format!("{} children, {} shapes of its own", p.children, p.pieces),
        format!(
            "State: {}",
            if states.is_empty() {
                "none".into()
            } else {
                states.join(", ")
            }
        ),
    ]
}
fn tree(ui: &Ui, picked: Id) -> Vec<(String, [u8; 4])> {
    let all = ui.inspect_tree();
    let at = all.iter().position(|t| t.1 == picked).unwrap_or(0);
    let start = (at.saturating_sub(TREE / 2)).min(all.len().saturating_sub(TREE));
    all[start..]
        .iter()
        .take(TREE)
        .filter_map(|&(depth, id)| {
            let c = ui.inspect(id)?;
            let color = if id == picked { PICKED } else { FAINT };
            let indent = "   ".repeat(depth.min(12));
            Some((format!("{indent}{} {}", c.kind, c.text), color))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Align, Style};

    fn named(key: NamedKey) -> Key {
        Key::Named(key)
    }
    #[test]
    fn it_goes_through_the_tree_and_draws_nothing_when_closed() {
        let mut ui = Ui::default();
        let v = Viewport::new(800, 600, 1.).unwrap();
        let page = ui.group(v.bounds());
        let ids = ["a", "b"].map(|name| {
            let id = ui.button(name, Style::Normal);
            ui.set_parent(id, Some(page));
            id
        });
        let label = ui.label("c", 14., Align::Start);
        ui.set_bounds(ids[0], Rect::new(0., 0., 50., 20.));
        let mut i = Inspector::default();
        assert!(!i.key(&ui, &named(NamedKey::ArrowDown)) && !i.is_open());
        assert!(i.key(&ui, &Key::Character("I".into())) && i.is_open());
        let mut text = Text::default();
        let mut scene = Scene::new(800, 600, 0);
        let facts = Facts {
            renderer: "CPU",
            atlas: 0,
            damage: 1.,
            regions: 1,
        };
        i.record(Cost::default());
        i.draw(&mut ui, &mut text, &mut scene, v, Some((5., 5.)), &facts);
        assert_eq!(i.seen, Some(ids[0]));
        assert!(scene.shapes() > 10);
        for (key, now) in [
            (NamedKey::ArrowDown, ids[1]),
            (NamedKey::ArrowDown, ids[1]),
            (NamedKey::ArrowUp, ids[0]),
            (NamedKey::ArrowLeft, page),
            (NamedKey::ArrowRight, ids[0]),
            (NamedKey::ArrowLeft, page),
            (NamedKey::ArrowDown, label),
        ] {
            assert!(i.key(&ui, &named(key)));
            assert_eq!(i.fixed, Some(now), "{key:?}");
        }
        // A control that is gone is let go of.
        ui.remove(label);
        i.draw(&mut ui, &mut text, &mut scene, v, None, &facts);
        assert_eq!(i.seen, None);
        assert!(i.key(&ui, &named(NamedKey::ArrowRight)));
        assert_eq!(i.fixed, Some(page), "starts at the top");
        assert!(i.key(&ui, &Key::Character("i".into())) && !i.is_open());
        assert!(i.covers() && !i.covers(), "once more without it");
    }
}
