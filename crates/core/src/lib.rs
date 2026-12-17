//! Shared logical geometry and redraw scheduling. No platform dependencies.

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }
    pub fn valid(self) -> bool {
        self.w > 0. && self.h > 0. && (self.x + self.w).is_finite() && (self.y + self.h).is_finite()
    }
    pub fn contains(self, x: f32, y: f32) -> bool {
        self.valid() && x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }
    pub fn inset(self, p: f32) -> Self {
        let p = p.max(0.).min(self.w.min(self.h).max(0.) * 0.5);
        Self::new(self.x + p, self.y + p, self.w - 2. * p, self.h - 2. * p)
    }
    pub fn scale(self, s: f32) -> Self {
        Self::new(self.x * s, self.y * s, self.w * s, self.h * s)
    }
    pub fn intersect(self, b: Self) -> Option<Self> {
        if !self.valid() || !b.valid() {
            return None;
        }
        let (x, y) = (self.x.max(b.x), self.y.max(b.y));
        let r = Self::new(
            x,
            y,
            (self.x + self.w).min(b.x + b.w) - x,
            (self.y + self.h).min(b.y + b.h) - y,
        );
        r.valid().then_some(r)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Viewport {
    width: u32,
    height: u32,
    scale: f32,
}
impl Viewport {
    /// A minimized window has no drawable viewport.
    pub fn new(width: u32, height: u32, scale: f32) -> Option<Self> {
        let v = Self {
            width,
            height,
            scale,
        };
        (scale.is_finite() && scale > 0. && v.bounds().valid()).then_some(v)
    }
    pub fn bounds(self) -> Rect {
        Rect::new(
            0.,
            0.,
            self.width as f32 / self.scale,
            self.height as f32 / self.scale,
        )
    }
    pub fn size(self) -> (u32, u32) {
        (self.width, self.height)
    }
    pub fn scale(self) -> f32 {
        self.scale
    }
    pub fn logical(self, x: f32, y: f32) -> (f32, f32) {
        (x / self.scale, y / self.scale)
    }
}

/// Coalesces changes until the host accepts a redraw. OS exposure events
/// can still repaint a clean frame. Suspension cancels outstanding requests.
#[derive(Default)]
pub struct Frames {
    viewport: Option<Viewport>,
    pending: bool,
}
impl Frames {
    pub fn resize(&mut self, v: Option<Viewport>) -> bool {
        if self.viewport == v {
            return false;
        }
        self.viewport = v;
        if v.is_none() {
            self.pending = false;
        }
        self.invalidate()
    }
    pub fn invalidate(&mut self) -> bool {
        if self.pending || self.viewport.is_none() {
            return false;
        }
        self.pending = true;
        true
    }
    pub fn begin(&mut self) -> Option<Viewport> {
        self.pending = false;
        self.viewport
    }
    pub fn viewport(&self) -> Option<Viewport> {
        self.viewport
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shared_edges() {
        let a = Rect::new(0., 0., 10., 10.);
        let b = Rect::new(10., 0., 3., 4.);
        assert!(!a.contains(10., 1.) && b.contains(10., 1.));
        assert_eq!(a.intersect(b), None);
        assert_eq!(
            a.intersect(Rect::new(-2., -2., 4., 4.)),
            Some(Rect::new(0., 0., 2., 2.))
        );
    }
    #[test]
    fn resize_and_suspend() {
        let mut f = Frames::default();
        assert!(!f.invalidate());
        assert!(f.resize(Viewport::new(800, 600, 1.)));
        assert!(!f.resize(Viewport::new(800, 600, 1.25)));
        let v = f.begin().unwrap();
        assert_eq!(v.bounds().w, 640.);
        assert_eq!(v.logical(25., 50.), (20., 40.));
        assert!(f.invalidate());
        assert!(!f.resize(Viewport::new(0, 600, 1.)));
        assert_eq!(f.begin(), None);
        assert!(f.resize(Some(v)));
        assert!(Viewport::new(1, 1, f32::NAN).is_none());
    }
}
