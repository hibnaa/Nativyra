//! Scroll bar. The owner keeps the offset, as with `VirtualList`.
use super::*;

pub struct Scrollbar {
    track: Id,
    content: f64,
    viewport: f64,
    offset: f64,
    axis: Axis,
    /// Distance between pointer and thumb start while dragging.
    grab: Option<f32>,
}
const MINIMUM: f32 = 28.;
impl Scrollbar {
    pub fn new(ui: &mut Ui) -> Self {
        Self::along(ui, Axis::Vertical)
    }
    /// Bar that lies along an axis.
    pub fn along(ui: &mut Ui, axis: Axis) -> Self {
        let track = ui.button("", Style::Flat);
        ui.set_tab_stop(track, false);
        ui.set_kind(track, Kind::ScrollBar(0.));
        Self {
            track,
            content: 0.,
            viewport: 0.,
            offset: 0.,
            axis,
            grab: None,
        }
    }
    pub fn id(&self) -> Id {
        self.track
    }
    fn thumb(&self, length: f32) -> (f32, f32) {
        let size = (f64::from(length) * self.viewport / self.content) as f32;
        let size = size.max(MINIMUM).min(length);
        let range = (self.content - self.viewport).max(1.);
        (((length - size) as f64 * self.offset / range) as f32, size)
    }
    fn length(&self, r: Rect) -> f32 {
        if self.axis == Axis::Vertical {
            r.h
        } else {
            r.w
        }
    }
    /// Hidden when everything fits.
    pub fn layout(&mut self, ui: &mut Ui, r: Rect, content: f64, offset: f64) {
        self.content = content;
        self.viewport = self.length(r).into();
        self.offset = offset;
        if !r.valid() || content <= self.viewport {
            ui.set_bounds(self.track, Rect::default());
            return;
        }
        ui.set_bounds(self.track, r);
        let (start, size) = self.thumb(self.length(r));
        let inset = 3.;
        let thick = (r.w.min(r.h) - 2. * inset).max(2.);
        let thumb = if self.axis == Axis::Vertical {
            Rect::new(inset, start + 1., thick, size - 2.)
        } else {
            Rect::new(start + 1., inset, size - 2., thick)
        };
        let paint = Paint(Ink::Foreground, 90);
        ui.set_pieces(self.track, vec![Piece::fill(thumb, thick * 0.5, paint)]);
        let fraction = offset / (content - self.viewport).max(1.);
        ui.set_kind(self.track, Kind::ScrollBar(fraction.clamp(0., 1.)));
    }
    /// New offset for a press or drag at a window position along the bar, `y`
    /// for a vertical one. Pressing beside the thumb centers it there.
    pub fn drag(&mut self, ui: &Ui, position: f32) -> Option<f64> {
        let r = ui.bounds(self.track).filter(|r| r.valid())?;
        let length = self.length(r);
        let (top, size) = self.thumb(length);
        let at = match self.axis {
            Axis::Vertical => position - r.y,
            Axis::Horizontal if ui.mirrored() => r.x + r.w - position,
            Axis::Horizontal => position - r.x,
        };
        let grab = *self.grab.get_or_insert(if (top..top + size).contains(&at) {
            at - top
        } else {
            size * 0.5
        });
        let free = f64::from(length - size).max(1.);
        let position = f64::from(at - grab).clamp(0., free);
        Some(position / free * (self.content - self.viewport))
    }
    /// Call when the pointer capture has ended.
    pub fn release(&mut self) {
        self.grab = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dragging_covers_the_whole_range() {
        let mut ui = Ui::default();
        let mut bar = Scrollbar::new(&mut ui);
        let r = Rect::new(90., 10., 12., 200.);
        let content = 20_000_000.;
        bar.layout(&mut ui, r, content, 0.);
        // Grab the thumb near its top. Not moving must not scroll.
        assert_eq!(bar.drag(&ui, 15.), Some(0.));
        assert_eq!(bar.drag(&ui, 1000.), Some(content - 200.));
        bar.release();
        let middle = bar.drag(&ui, 110.).unwrap();
        assert!((middle - (content - 200.) / 2.).abs() < 1.);
        bar.release();
        let mut across = Scrollbar::along(&mut ui, Axis::Horizontal);
        across.layout(&mut ui, Rect::new(10., 90., 200., 12.), 2000., 0.);
        assert_eq!(across.drag(&ui, 15.), Some(0.));
        assert_eq!(across.drag(&ui, 1000.), Some(1800.));
        across.release();
        ui.set_direction(Direction::RightToLeft);
        assert_eq!(across.drag(&ui, 10.), Some(1800.), "the end is on the left");
        bar.layout(&mut ui, r, 100., 0.);
        assert_eq!(bar.drag(&ui, 50.), None);
        assert!(!ui.bounds(bar.id()).unwrap().valid());
    }
}
