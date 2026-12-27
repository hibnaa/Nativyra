//! Vertical scroll bar. The owner keeps the offset, as with `VirtualList`.
use super::*;

pub struct Scrollbar {
    track: Id,
    content: f64,
    viewport: f64,
    offset: f64,
    /// Distance between pointer and thumb top while dragging.
    grab: Option<f32>,
}
const MINIMUM: f32 = 28.;
impl Scrollbar {
    pub fn new(ui: &mut Ui) -> Self {
        let track = ui.button("", Style::Flat);
        ui.set_tab_stop(track, false);
        ui.set_kind(track, Kind::ScrollBar(0.));
        Self {
            track,
            content: 0.,
            viewport: 0.,
            offset: 0.,
            grab: None,
        }
    }
    pub fn id(&self) -> Id {
        self.track
    }
    fn thumb(&self, height: f32) -> (f32, f32) {
        let size = (f64::from(height) * self.viewport / self.content) as f32;
        let size = size.max(MINIMUM).min(height);
        let range = (self.content - self.viewport).max(1.);
        (((height - size) as f64 * self.offset / range) as f32, size)
    }
    /// Hidden when everything fits.
    pub fn layout(&mut self, ui: &mut Ui, r: Rect, content: f64, offset: f64) {
        self.content = content;
        self.viewport = r.h.into();
        self.offset = offset;
        if !r.valid() || content <= self.viewport {
            ui.set_bounds(self.track, Rect::default());
            return;
        }
        ui.set_bounds(self.track, r);
        let (y, h) = self.thumb(r.h);
        let inset = 3.;
        let thumb = Rect::new(inset, y + 1., (r.w - 2. * inset).max(2.), h - 2.);
        let paint = Paint(Ink::Foreground, 90);
        ui.set_pieces(self.track, vec![Piece::fill(thumb, thumb.w * 0.5, paint)]);
        let fraction = offset / (content - self.viewport).max(1.);
        ui.set_kind(self.track, Kind::ScrollBar(fraction.clamp(0., 1.)));
    }
    /// New offset for a press or drag at window position `y`. Pressing beside
    /// the thumb centers it there.
    pub fn drag(&mut self, ui: &Ui, y: f32) -> Option<f64> {
        let r = ui.bounds(self.track).filter(|r| r.valid())?;
        let (top, size) = self.thumb(r.h);
        let at = y - r.y;
        let grab = *self.grab.get_or_insert(if (top..top + size).contains(&at) {
            at - top
        } else {
            size * 0.5
        });
        let free = f64::from(r.h - size).max(1.);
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
        bar.layout(&mut ui, r, 100., 0.);
        assert_eq!(bar.drag(&ui, 50.), None);
        assert!(!ui.bounds(bar.id()).unwrap().valid());
    }
}
