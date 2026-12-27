//! Size and appearance of the controls in [`widget`](super::widget).
use super::{
    arrange::{FIELD, NARROW},
    widget::{KNOB, STEPPER, Widget},
    *,
};
use nativyra_layout::Axis;

/// Box, dot or track in front of a text, and the space behind it.
const MARK: f32 = 18.;
const TRACK: f32 = 34.;
const SPACE: f32 = 8.;
/// Room for the focus ring on both sides of the content.
const EDGE: f32 = 5.;
/// Room for the arrow of a combo box.
const ARROW: f32 = 26.;

type Point = (f32, f32);

/// Drawing area of one control in physical pixels.
struct Pen<'a> {
    scene: &'a mut Scene,
    r: Rect,
    clip: Rect,
    s: f32,
    dim: u8,
    mirrored: bool,
}
impl Pen<'_> {
    /// Rectangle relative to the start of the control, in logical pixels.
    fn place(&self, x: f32, y: f32, w: f32, h: f32) -> Rect {
        let (x, y, w, h) = (x * self.s, y * self.s, w * self.s, h * self.s);
        let x = if self.mirrored { self.r.w - x - w } else { x };
        Rect::new(self.r.x + x, self.r.y + y, w, h)
    }
    fn color(&self, hex: u32, alpha: u8) -> [u8; 4] {
        let mut color = rgb(hex);
        color[3] = (u32::from(alpha) * u32::from(self.dim) / 255) as u8;
        color
    }
    fn fill(&mut self, r: Rect, radius: f32, color: [u8; 4]) {
        self.scene
            .fill_clipped(r, radius * self.s, color, self.clip);
    }
    fn border(&mut self, r: Rect, radius: f32, width: f32, color: [u8; 4]) {
        let (radius, width) = (radius * self.s, width * self.s);
        self.scene.border(r, radius, width, color, self.clip);
    }
    /// Connected lines inside `r`, with points from 0 to 1.
    fn lines(&mut self, r: Rect, points: &[Point], width: f32, color: [u8; 4]) {
        let at = |p: Point| (r.x + p.0 * r.w, r.y + p.1 * r.h);
        for pair in points.windows(2) {
            let (from, to) = (at(pair[0]), at(pair[1]));
            self.scene.line(from, to, width * self.s, color, self.clip);
        }
        // Without these, corners have a notch.
        for &p in points {
            let ((x, y), w) = (at(p), width * self.s);
            let dot = Rect::new(x - w * 0.5, y - w * 0.5, w, w);
            self.scene.fill_clipped(dot, w * 0.5, color, self.clip);
        }
    }
    /// Arrow head pointing up or down.
    fn arrow(&mut self, x: f32, y: f32, down: bool, color: [u8; 4]) {
        let r = self.place(x, y, 8., 4.);
        let (a, b) = if down { (0., 1.) } else { (1., 0.) };
        self.lines(r, &[(0., a), (0.5, b), (1., a)], 1.5, color);
    }
}

impl Ui {
    /// Natural size, or None for controls that are measured like others.
    pub(super) fn natural_size(
        &self,
        widget: &Widget,
        c: &Control,
        limit: Option<f32>,
        line: f32,
        width: &mut dyn FnMut(&str) -> f32,
    ) -> Option<(f32, f32)> {
        let mut captioned = |mark: f32| {
            let text = if c.text.is_empty() {
                0.
            } else {
                SPACE + width(&c.text)
            };
            // The text can be cut off, the mark can not.
            let (mark, whole) = (mark + 2. * EDGE, mark + text + 2. * EDGE);
            let w = limit.map_or(whole, |l| l.max(mark).min(whole));
            (w, line.max(MARK) + 8.)
        };
        let field = |least: f32| limit.map_or(FIELD, |l| l.clamp(least, FIELD));
        Some(match widget {
            Widget::Check(_) => captioned(MARK),
            Widget::Switch(_) => captioned(TRACK),
            Widget::Item { tab: true } => (width(&c.text) + 24., line + 14.),
            Widget::Item { tab: false } => captioned(MARK),
            Widget::Slider(_) => (field(NARROW), 24.),
            Widget::Number { .. } => (field(NARROW + STEPPER), line + 12.),
            Widget::Combo { .. } => (field(NARROW + ARROW), line + 12.),
            Widget::Link => {
                let w = width(&c.text) + 2. * EDGE;
                (limit.map_or(w, |l| l.min(w)), line + 4.)
            }
            Widget::Picture { image, .. } => {
                let (w, h) = image.0.size();
                let (w, h) = (w as f32, h as f32);
                let width = limit.map_or(w, |l| l.min(w));
                (width, h * width / w)
            }
            Widget::Progress(_) => (field(NARROW), 8.),
            Widget::Splitter { .. } => (8., 8.),
            _ => return None,
        })
    }

    /// Returns false for controls that look like others.
    pub(super) fn draw_widget(
        &self,
        item: &Painted,
        t: &Theme,
        text: &mut Text,
        scene: &mut Scene,
        s: f32,
    ) -> bool {
        let c = self.controls.content(item.slot);
        let Some(widget) = c.widget.as_deref() else {
            return false;
        };
        if matches!(
            widget,
            Widget::Number { .. }
                | Widget::Choices { .. }
                | Widget::Tree(_)
                | Widget::Rows { .. }
                | Widget::Branch { .. }
        ) {
            return false;
        }
        if matches!(widget, Widget::Picture { .. }) {
            self.draw_picture(item, t, scene, s);
            return true;
        }
        let node = self.controls.node(item.slot);
        let (w, h) = (node.rect.w, node.rect.h);
        let hover = self.hover == Some(node.id);
        let pressed = self.pressed == Some(node.id);
        let focus = self.focus == Some(node.id) && self.keyboard;
        let mut pen = Pen {
            scene,
            r: node.rect.scale(s),
            clip: item.clip,
            s,
            dim: if item.enabled { 255 } else { 100 },
            mirrored: self.mirrored(),
        };
        let whole = pen.r;
        let ring = pen.color(t.focus, 255);
        // Fill behind a mark while it is touched.
        let touched = match (hover, pressed) {
            (true, true) => 90,
            (true, false) => 40,
            _ => 0,
        };
        // Start, room and paint of the text.
        let mut caption = (0., w);
        let mut ink = pen.color(t.foreground, 255);
        let mut align = c.align;
        let mut shown = c.text.as_str();
        match widget {
            Widget::Check(state) => {
                let r = pen.place(EDGE, (h - MARK) * 0.5, MARK, MARK);
                self.draw_mark(&mut pen, t, r, 4., *state != Check::Off, touched);
                let on = pen.color(t.on_accent, 255);
                match state {
                    Check::Off => {}
                    Check::On => pen.lines(r, &[(0.24, 0.52), (0.43, 0.7), (0.77, 0.32)], 2., on),
                    Check::Mixed => pen.lines(r, &[(0.27, 0.5), (0.73, 0.5)], 2., on),
                }
                caption = (EDGE + MARK + SPACE, w - MARK - SPACE - 2. * EDGE);
            }
            Widget::Item { tab: true } => {
                align = Align::Center;
                let selected = self.is_chosen(node.id);
                if touched > 0 {
                    let tint = pen.color(t.foreground, touched / 2);
                    pen.fill(whole, 4., tint);
                }
                if selected {
                    let line = pen.place(6., h - 2.5, w - 12., 2.5);
                    let accent = pen.color(t.accent, 255);
                    pen.fill(line, 1.2, accent);
                } else {
                    ink = pen.color(t.foreground, 170);
                }
            }
            Widget::Item { tab: false } => {
                let on = self.is_chosen(node.id);
                let r = pen.place(EDGE, (h - MARK) * 0.5, MARK, MARK);
                self.draw_mark(&mut pen, t, r, MARK * 0.5, on, touched);
                if on {
                    let dot = pen.color(t.on_accent, 255);
                    pen.fill(r.inset(5.5 * s), MARK, dot);
                }
                caption = (EDGE + MARK + SPACE, w - MARK - SPACE - 2. * EDGE);
            }
            Widget::Switch(on) => {
                let r = pen.place(EDGE, (h - MARK) * 0.5, TRACK, MARK);
                self.draw_mark(&mut pen, t, r, MARK * 0.5, *on, touched);
                let x = if *on { TRACK - MARK + 4. } else { 4. };
                let knob = pen.place(EDGE + x, (h - MARK) * 0.5 + 4., MARK - 8., MARK - 8.);
                let color = if *on {
                    pen.color(t.on_accent, 255)
                } else {
                    pen.color(t.foreground, 200)
                };
                pen.fill(knob, MARK, color);
                caption = (EDGE + TRACK + SPACE, w - TRACK - SPACE - 2. * EDGE);
            }
            Widget::Combo { .. } => {
                let face = pen.color(t.surface, 255);
                let edge = pen.color(t.secondary, 255);
                pen.fill(whole, 4., face);
                pen.border(whole, 4., 1., edge);
                if touched > 0 {
                    let tint = pen.color(t.foreground, touched / 2);
                    pen.fill(whole, 4., tint);
                }
                let sign = pen.color(t.foreground, 200);
                pen.arrow(w - ARROW + 9., h * 0.5 - 2., true, sign);
                if c.text.is_empty()
                    && let Some(hint) = &c.placeholder
                {
                    shown = hint;
                    ink = pen.color(t.foreground, 130);
                }
                caption = (8., w - 8. - ARROW);
            }
            Widget::Link => {
                ink = pen.color(t.accent, 255);
                caption = (EDGE, w - 2. * EDGE);
            }
            Widget::Slider(span) => {
                let way = (w - 2. * KNOB).max(0.);
                let part = way * span.fraction() as f32;
                let line = pen.place(KNOB, h * 0.5 - 2., way, 4.);
                let back = pen.color(t.foreground, 70);
                pen.fill(line, 2., back);
                let accent = pen.color(t.accent, 255);
                let done = pen.place(KNOB, h * 0.5 - 2., part, 4.);
                pen.fill(done, 2., accent);
                let knob = pen.place(part, h * 0.5 - KNOB, 2. * KNOB, 2. * KNOB);
                // Opaque, so that the line does not shine through.
                pen.scene
                    .fill_clipped(knob, KNOB * s, rgb(t.surface), pen.clip);
                pen.fill(knob, KNOB, accent);
                if touched > 0 {
                    let tint = pen.color(t.on_accent, touched);
                    pen.fill(knob, KNOB, tint);
                }
            }
            Widget::Progress(part) => {
                let back = pen.color(t.foreground, 50);
                pen.fill(whole, h * 0.5, back);
                let (part, alpha) = part.map_or((1., 110), |p| (p as f32, 255));
                let done = pen.place(0., 0., w * part, h);
                let accent = pen.color(t.accent, alpha);
                pen.fill(done, h * 0.5, accent);
            }
            Widget::Splitter { axis, .. } => {
                let active = hover || pressed || focus;
                let width = if active { 3. } else { 1. };
                let line = if *axis == Axis::Horizontal {
                    pen.place((w - width) * 0.5, 0., width, h)
                } else {
                    pen.place(0., (h - width) * 0.5, w, width)
                };
                let color = if focus {
                    ring
                } else if active {
                    pen.color(t.accent, 255)
                } else {
                    pen.color(t.foreground, 60)
                };
                pen.fill(line, 0., color);
                return true;
            }
            _ => {}
        }
        if focus {
            pen.border(whole, 4., 2., ring);
        }
        if shown.is_empty() || matches!(widget, Widget::Slider(_) | Widget::Progress(_)) {
            return true;
        }
        let area = pen.place(caption.0, 0., caption.1.max(0.), h);
        let size = (self.font(c) * s).min(area.h / 1.4);
        if let Some(image) = text.elided_label(shown, size, ink, area.w) {
            let (width, height) = image.size();
            let (width, height) = (width as f32, height as f32);
            let x = area.x + (area.w - width) * self.offset(align);
            let y = area.y + (area.h - height) * 0.5;
            pen.scene.blit(x, y, image, pen.clip);
            if matches!(widget, Widget::Link) {
                let line = Rect::new(x, y + height - 2. * s, width, s.max(1.));
                pen.fill(line, 0., ink);
            }
        }
        true
    }
    /// Box or track that is filled when on.
    fn draw_mark(&self, pen: &mut Pen, t: &Theme, r: Rect, radius: f32, on: bool, touched: u8) {
        let color = if on {
            pen.color(t.accent, 255)
        } else {
            pen.color(t.surface, 255)
        };
        pen.fill(r, radius, color);
        if !on {
            let edge = pen.color(t.foreground, 150);
            pen.border(r, radius, 1.5, edge);
        }
        if touched > 0 {
            let tint = pen.color(if on { t.on_accent } else { t.foreground }, touched);
            pen.fill(r, radius, tint);
        }
    }
    /// Check box, frame and line of a table row.
    pub(super) fn draw_marks(
        &self,
        item: &Painted,
        t: &Theme,
        scene: &mut Scene,
        s: f32,
        marks: &semantics::Marks,
    ) {
        let node = self.controls.node(item.slot);
        let (w, h) = (node.rect.w, node.rect.h);
        let mut pen = Pen {
            scene,
            r: node.rect.scale(s),
            clip: item.clip,
            s,
            dim: if item.enabled { 255 } else { 100 },
            mirrored: self.mirrored(),
        };
        if let Some(on) = marks.check {
            let side = 16f32.min(h);
            let r = pen.place((table::CHECK - side) * 0.5, (h - side) * 0.5, side, side);
            self.draw_mark(&mut pen, t, r, 4., on, 0);
            if on {
                let ink = pen.color(t.on_accent, 255);
                pen.lines(r, &[(0.24, 0.52), (0.43, 0.7), (0.77, 0.32)], 2., ink);
            }
        }
        if let Some(x) = marks.edge {
            let line = pen.place(x - 1., 0., 1., h);
            let ink = pen.color(t.foreground, 70);
            pen.fill(line, 0., ink);
        }
        let table = self.controls.node(node.parent);
        if let Some(r) = marks.frame
            && self.focus == Some(table.id)
        {
            let (x, end) = (r.x.max(0.), (r.x + r.w).min(w));
            let frame = pen.place(x + 1., r.y + 1., (end - x - 2.).max(0.), r.h - 2.);
            let ink = pen.color(t.focus, 255);
            pen.border(frame, 2., 1.5, ink);
        }
    }
    /// Buttons at the end of a number field.
    pub(super) fn draw_steppers(&self, item: &Painted, t: &Theme, scene: &mut Scene, s: f32) {
        let node = self.controls.node(item.slot);
        let (w, h) = (node.rect.w, node.rect.h);
        let mut pen = Pen {
            scene,
            r: node.rect.scale(s),
            clip: item.clip,
            s,
            dim: if item.enabled { 255 } else { 100 },
            mirrored: self.mirrored(),
        };
        let sign = pen.color(t.foreground, 200);
        let x = w - STEPPER + 5.;
        pen.arrow(x, h * 0.27 - 2., false, sign);
        pen.arrow(x, h * 0.73 - 2., true, sign);
    }
}
