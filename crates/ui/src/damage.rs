//! Regions to repaint. A few separate rectangles keep two small changes at
//! opposite window corners from repainting everything between them.
use super::*;

pub(super) const LIMIT: usize = 4;

#[derive(Default)]
pub(super) struct Damage(Vec<Rect>);

fn area(r: Rect) -> f32 {
    r.w * r.h
}
fn union(a: Rect, b: Rect) -> Rect {
    let (x, y) = (a.x.min(b.x), a.y.min(b.y));
    let (right, bottom) = ((a.x + a.w).max(b.x + b.w), (a.y + a.h).max(b.y + b.h));
    Rect::new(x, y, right - x, bottom - y)
}
/// Area painted needlessly when both are joined. Negative for an overlap.
fn waste(a: Rect, b: Rect) -> f32 {
    area(union(a, b)) - area(a) - area(b)
}
/// One region is cheaper than two when little is added. The fixed part stands
/// for the cost of going through the scene again.
fn close(a: Rect, b: Rect) -> bool {
    waste(a, b) <= 1024. + (area(a) + area(b)) * 0.25
}

impl Damage {
    pub fn add(&mut self, mut r: Rect) {
        loop {
            // A grown region can reach others that were apart before.
            while let Some(i) = self.0.iter().position(|&old| close(old, r)) {
                r = union(r, self.0.swap_remove(i));
            }
            self.0.push(r);
            if self.0.len() <= LIMIT {
                return;
            }
            let pairs = (0..self.0.len()).flat_map(|b| (0..b).map(move |a| (a, b)));
            let cost = |&(a, b): &(usize, usize)| waste(self.0[a], self.0[b]);
            let Some((a, b)) = pairs.min_by(|x, y| cost(x).total_cmp(&cost(y))) else {
                return;
            };
            // Later first, so that the other index stays valid.
            let later = self.0.swap_remove(b);
            r = union(self.0.swap_remove(a), later);
        }
    }
}

impl Ui {
    /// Report a logical rectangle whose pixels are out of date.
    pub(super) fn damage(&mut self, r: Rect) {
        // Before the first frame everything is damaged anyway.
        if let Some((v, _)) = self.painted
            && let Some(r) = r.intersect(v.bounds())
        {
            self.damage.add(r);
        }
    }
    pub(super) fn mark(&mut self, id: Id) {
        if let Some(slot) = self.slot(id) {
            #[cfg(feature = "inspect")]
            self.trace.add(id);
            self.damage(self.extent(slot, self.controls.node(slot).rect));
        }
    }
    /// Consume physical damage once for a persistent framebuffer. A new
    /// viewport or palette always requires full repaint. Returns one rectangle
    /// around everything, see [`take_damage_rects`](Self::take_damage_rects).
    pub fn take_damage(&mut self, v: Viewport) -> Option<Rect> {
        self.take_damage_rects(v).into_iter().reduce(union)
    }
    /// Like [`take_damage`](Self::take_damage), but at most four rectangles
    /// that are far enough apart to be painted one by one. Empty without
    /// damage. They may overlap, which is harmless because painting a region
    /// starts by clearing it.
    pub fn take_damage_rects(&mut self, v: Viewport) -> Vec<Rect> {
        let mut damage = std::mem::take(&mut self.damage.0);
        let screen = v.bounds().scale(v.scale());
        if self.painted.replace((v, self.theme)) != Some((v, self.theme)) {
            let (w, h) = v.size();
            return vec![Rect::new(0., 0., w as f32, h as f32)];
        }
        damage.retain_mut(|r| {
            let physical = r.scale(v.scale()).intersect(screen);
            *r = physical.unwrap_or_default();
            physical.is_some()
        });
        damage
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn distant_changes_stay_apart_and_near_ones_join() {
        let mut u = Ui::default();
        let v = Viewport::new(2000, 1000, 2.).unwrap();
        let mut place = |x, y| {
            let id = u.button("", Style::Normal);
            u.set_bounds(id, Rect::new(x, y, 50., 20.));
            id
        };
        let ids = [
            place(0., 0.),
            place(0., 20.),
            place(900., 0.),
            place(0., 470.),
            place(900., 470.),
            place(450., 470.),
        ];
        assert_eq!(u.take_damage_rects(v), [Rect::new(0., 0., 2000., 1000.)]);
        assert!(u.take_damage_rects(v).is_empty());
        for id in &ids[..5] {
            u.set_style(*id, Style::Accent);
        }
        let rects = u.take_damage_rects(v);
        assert_eq!(rects.len(), 4);
        assert_eq!(rects[0], Rect::new(0., 0., 100., 80.));
        assert!(rects.iter().map(|&r| area(r)).sum::<f32>() < 25_000.);
        // A fifth region joins the cheapest pair and covers all changes.
        for id in ids {
            u.set_style(id, Style::Secondary);
        }
        let rects = u.take_damage_rects(v);
        assert!(rects.len() <= LIMIT);
        for id in ids {
            let r = u.bounds(id).unwrap().scale(2.);
            assert!(rects.iter().any(|d| d.intersect(r) == Some(r)));
        }
        u.set_style(ids[0], Style::Accent);
        u.set_style(ids[4], Style::Accent);
        assert_eq!(u.take_damage(v), Some(Rect::new(0., 0., 1900., 980.)));
    }
}
