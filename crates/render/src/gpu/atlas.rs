//! Persistent placement of images on atlas pages, without any GPU calls.
//!
//! Images keep their place across frames, so a frame uploads only what is new.
//! Images that left the scene stay until their space is needed.
use crate::Pixels;
use std::{
    collections::HashMap,
    sync::{Arc, Weak},
};

/// Pages of one sheet that a scene can use at the same time.
pub(super) const PAGES: usize = 4;
/// Pages stay below this many pixels per side even if the device allows more.
pub(super) const SIDE: u32 = 4096;
/// Sheets below this many texels are not worth shrinking.
const LARGE: u32 = 1024 * 1024;

/// Reclaim a large atlas in the first small frame. If the scene grows again
/// right after that, wait for more small frames each time, so that repeating
/// patterns settle on one allocation.
#[derive(Default)]
pub(super) struct AtlasPolicy {
    /// Small frames to sit out before shrinking.
    patience: u8,
    small: u8,
    /// Consecutive frames that needed the current size.
    calm: u8,
    /// Frames since the last shrink, if that was recent.
    shrunk: Option<u8>,
}
impl AtlasPolicy {
    pub fn resize(&mut self, (w, h): (u32, u32), width: u32, height: u32) -> bool {
        if w < width || h < height {
            self.grow();
            return true;
        }
        self.shrunk = self.shrunk.filter(|n| *n < 4).map(|n| n + 1);
        if w * h >= LARGE && w * h > 4 * width * height {
            self.calm = 0;
            if self.small < self.patience {
                self.small += 1;
                return false;
            }
            self.small = 0;
            self.shrunk = Some(0);
            return true;
        }
        self.small = 0;
        self.calm = self.calm.saturating_add(1);
        if self.calm == u8::MAX {
            self.patience = 0;
        }
        false
    }
    fn grow(&mut self) {
        if self.shrunk.take().is_some() {
            self.patience = (self.patience * 2).clamp(1, 16);
        }
        self.small = 0;
    }
}

/// A horizontal strip. Free spans are sorted, separate and never empty.
struct Shelf {
    y: u32,
    h: u32,
    used: u32,
    free: Vec<(u32, u32)>,
}
pub(super) struct Page {
    /// Identifies the texture that holds this page.
    pub id: u64,
    pub width: u32,
    pub height: u32,
    /// From top to bottom, without gaps. The last one is never empty.
    shelves: Vec<Shelf>,
}
impl Page {
    fn new(width: u32, height: u32) -> Self {
        Self {
            id: 0,
            width,
            height,
            shelves: Vec::new(),
        }
    }
    fn end(&self) -> u32 {
        self.shelves.last().map_or(0, |s| s.y + s.h)
    }
    fn place(&mut self, w: u32, h: u32) -> Option<(u32, u32)> {
        if w > self.width || h > self.height {
            return None;
        }
        let room = |s: &Shelf| s.h >= h && s.free.iter().any(|f| f.1 >= w);
        let best = |tight: bool| {
            let limit = if tight { h + h / 4 + 1 } else { u32::MAX };
            (0..self.shelves.len())
                .filter(|&i| self.shelves[i].h <= limit && room(&self.shelves[i]))
                .min_by_key(|&i| (self.shelves[i].h, self.shelves[i].used == 0))
        };
        let end = self.end();
        let i = if let Some(i) = best(true) {
            i
        } else if h <= self.height - end {
            self.shelves.push(Shelf {
                y: end,
                h,
                used: 0,
                free: vec![(0, self.width)],
            });
            self.shelves.len() - 1
        } else {
            best(false)?
        };
        if self.shelves[i].used == 0 && self.shelves[i].h > h {
            let s = &mut self.shelves[i];
            let rest = Shelf {
                y: s.y + h,
                h: s.h - h,
                used: 0,
                free: vec![(0, self.width)],
            };
            s.h = h;
            self.shelves.insert(i + 1, rest);
        }
        let s = &mut self.shelves[i];
        s.used += 1;
        let f = s.free.iter().position(|f| f.1 >= w)?;
        let x = s.free[f].0;
        s.free[f].0 += w;
        s.free[f].1 -= w;
        if s.free[f].1 == 0 {
            s.free.remove(f);
        }
        Some((x, s.y))
    }
    fn free(&mut self, x: u32, y: u32, w: u32) {
        let Ok(mut i) = self.shelves.binary_search_by_key(&y, |s| s.y) else {
            return;
        };
        let s = &mut self.shelves[i];
        s.used -= 1;
        let f = s.free.partition_point(|f| f.0 < x);
        s.free.insert(f, (x, w));
        if f + 1 < s.free.len() && x + w == s.free[f + 1].0 {
            s.free[f].1 += s.free.remove(f + 1).1;
        }
        if f > 0 && s.free[f - 1].0 + s.free[f - 1].1 == x {
            s.free[f - 1].1 += s.free.remove(f).1;
        }
        if s.used > 0 {
            return;
        }
        // Empty neighbors join, so that other heights can use the space.
        if i + 1 < self.shelves.len() && self.shelves[i + 1].used == 0 {
            self.shelves[i].h += self.shelves.remove(i + 1).h;
        }
        if i > 0 && self.shelves[i - 1].used == 0 {
            self.shelves[i - 1].h += self.shelves.remove(i).h;
            i -= 1;
        }
        if i + 1 == self.shelves.len() {
            self.shelves.pop();
        }
    }
}

/// Image address and tile. The weak reference in the entry keeps the address
/// from being reused without retaining the pixels.
type Tile = (usize, u32);
struct Entry {
    image: Weak<Pixels>,
    /// Part of the image: x, y, width and height.
    part: [u32; 4],
    page: usize,
    x: u32,
    y: u32,
    /// Last frame that showed it.
    frame: u64,
}
pub(super) struct Upload {
    pub image: Arc<Pixels>,
    pub part: [u32; 4],
    pub page: usize,
    pub x: u32,
    pub y: u32,
}
/// The scene needs more than [`PAGES`] pages of the largest size.
#[derive(Debug)]
pub(super) struct Full;

type Packed = (Vec<Page>, Vec<(Tile, usize, u32, u32)>);

/// Pages of one texel format.
pub(super) struct Sheet {
    pub side: u32,
    pub pages: Vec<Page>,
    entries: HashMap<Tile, Entry>,
    frame: u64,
    next: u64,
    policy: AtlasPolicy,
    /// Tiles of this frame that have no texels on the GPU yet.
    fresh: Vec<Tile>,
    views: Vec<View>,
}
/// What one of the windows that share the pages showed last.
struct View {
    id: u64,
    frame: u64,
    /// Texels in that frame.
    demand: u64,
}
impl Sheet {
    pub fn new(side: u32) -> Self {
        Self {
            side,
            pages: Vec::new(),
            entries: HashMap::new(),
            frame: 0,
            next: 0,
            policy: AtlasPolicy::default(),
            fresh: Vec::new(),
            views: Vec::new(),
        }
    }
    /// Start a frame of a window. It replaces the previous one of the window.
    pub fn begin(&mut self, view: u64) {
        self.frame += 1;
        self.fresh.clear();
        self.leave(view);
        self.views.push(View {
            id: view,
            frame: self.frame,
            demand: 0,
        });
    }
    /// A window is gone. Its images stay until their space is needed.
    pub fn leave(&mut self, view: u64) {
        self.views.retain(|v| v.id != view);
    }
    pub fn views(&self) -> usize {
        self.views.len()
    }
    /// Tiles overlapping `visible` (x0, y0, x1, y1 in image pixels) as index
    /// and inner part. Images that fit on a page are one tile. Tiles of larger
    /// ones store one more pixel on every side for filtering.
    pub fn tiles(
        side: u32,
        (w, h): (u32, u32),
        visible: [f32; 4],
    ) -> impl Iterator<Item = (u32, [u32; 4])> {
        let split = move |size: u32| if size <= side { size } else { side - 2 };
        let (tw, th) = (split(w), split(h));
        let columns = w.div_ceil(tw);
        let range = |a: f32, b: f32, size: u32, tile: u32| {
            let first = (a.max(0.) as u32).min(size - 1) / tile;
            let last = (b.ceil().max(1.) as u32).min(size) - 1;
            first..=(last / tile).max(first)
        };
        let xs = range(visible[0], visible[2], w, tw);
        range(visible[1], visible[3], h, th).flat_map(move |j| {
            xs.clone().map(move |i| {
                let (x, y) = (i * tw, j * th);
                (j * columns + i, [x, y, tw.min(w - x), th.min(h - y)])
            })
        })
    }
    /// The part stored for a tile, including the filtering border.
    fn stored(image: &Pixels, [x, y, w, h]: [u32; 4]) -> [u32; 4] {
        let (x0, y0) = (x.saturating_sub(1), y.saturating_sub(1));
        let x1 = (x + w + 1).min(image.width);
        let y1 = (y + h + 1).min(image.height);
        [x0, y0, x1 - x0, y1 - y0]
    }
    /// Announce a tile of this frame's scene.
    pub fn want(&mut self, image: &Arc<Pixels>, tile: u32, inner: [u32; 4]) {
        let key = (Arc::as_ptr(image) as usize, tile);
        let e = self.entries.entry(key).or_insert_with(|| {
            self.fresh.push(key);
            Entry {
                image: Arc::downgrade(image),
                part: Self::stored(image, inner),
                page: usize::MAX,
                x: 0,
                y: 0,
                frame: 0,
            }
        });
        if e.frame != self.frame {
            e.frame = self.frame;
            if let Some(view) = self.views.last_mut() {
                view.demand += u64::from(e.part[2]) * u64::from(e.part[3]);
            }
        }
    }
    /// Page, position and stored part of a tile after [`Self::commit`].
    pub fn find(&self, image: &Arc<Pixels>, tile: u32) -> (usize, u32, u32, [u32; 4]) {
        let e = &self.entries[&(Arc::as_ptr(image) as usize, tile)];
        (e.page, e.x, e.y, e.part)
    }
    fn capacity(pages: &[Page]) -> u32 {
        // At most PAGES * SIDE * SIDE, which fits.
        pages.iter().map(|p| p.width * p.height).sum()
    }
    /// Place all announced tiles. Pages with a new `id` need a new texture.
    pub fn commit(&mut self) -> Result<(), Full> {
        let capacity = Self::capacity(&self.pages);
        let demand: u64 = self.views.iter().map(|v| v.demand).sum();
        let demand = demand.clamp(1, u64::from(capacity.max(1))) as u32;
        if capacity > 0
            && self.policy.resize((capacity, 1), demand, 1)
            && let Ok(packed) = self.pack(true)
            && Self::capacity(&packed.0) <= capacity / 2
        {
            self.adopt(packed);
            return Ok(());
        }
        let result = self.place_fresh();
        if result.is_err() {
            self.clear();
        }
        result
    }
    /// Forget everything, including the pages.
    pub fn clear(&mut self) {
        self.pages.clear();
        self.entries.clear();
        self.fresh.clear();
    }
    fn place_fresh(&mut self) -> Result<(), Full> {
        // Tall images first wastes less space on every shelf.
        let mut fresh = std::mem::take(&mut self.fresh);
        fresh.sort_by_key(|key| std::cmp::Reverse(self.entries[key].part[3]));
        let (mut evicted, mut alone) = (false, false);
        let mut i = 0;
        while let Some(key) = fresh.get(i) {
            let [.., w, h] = self.entries[key].part;
            let mut pages = self.pages.iter_mut().enumerate();
            if let Some((page, (x, y))) = pages.find_map(|(n, p)| Some((n, p.place(w, h)?))) {
                let e = self.entries.get_mut(key).unwrap();
                (e.page, e.x, e.y) = (page, x, y);
                i += 1;
            } else if !evicted {
                evicted = true;
                self.evict(true);
            } else if self.pages.len() < PAGES {
                // Doubling the total keeps the number of allocations small.
                let sizes = fresh[i..].iter().map(|key| {
                    let [.., w, h] = self.entries[key].part;
                    (w, h)
                });
                let min = Self::capacity(&self.pages);
                let mut page = Self::sized(self.side, sizes, min);
                self.policy.grow();
                self.next += 1;
                page.id = self.next;
                self.pages.push(page);
            } else if self.views.len() > 1 && !alone {
                // The current scene comes first. Others upload theirs again.
                alone = true;
                self.evict(false);
            } else {
                let packed = self.pack(false)?;
                self.policy.grow();
                self.adopt(packed);
                return Ok(());
            }
        }
        self.fresh = fresh;
        Ok(())
    }
    /// Frames whose images stay: the current one, or the last of each window.
    /// An image that several windows show counts for the latest of them only,
    /// so at worst it is uploaded again.
    fn kept(&self, others: bool) -> Vec<u64> {
        let last = self.views.iter().map(|v| v.frame);
        last.filter(|&f| others || f == self.frame).collect()
    }
    /// Give up the space of everything else.
    fn evict(&mut self, others: bool) {
        let (kept, pages) = (self.kept(others), &mut self.pages);
        self.entries.retain(|_, e| {
            let keep = kept.contains(&e.frame);
            if !keep {
                pages[e.page].free(e.x, e.y, e.part[2]);
            }
            keep
        });
    }
    /// The smallest page that holds all `sizes`, or the largest possible one.
    fn sized(side: u32, sizes: impl Iterator<Item = (u32, u32)> + Clone, min: u32) -> Page {
        let widest = sizes.clone().map(|s| s.0).max().unwrap_or(1);
        let area: u64 = sizes
            .clone()
            .map(|(w, h)| u64::from(w) * u64::from(h))
            .sum();
        let goal = area
            .max(u64::from(min))
            .min(u64::from(side) * u64::from(side));
        let mut width = widest.max(512).next_power_of_two().min(side);
        let mut height = 128.min(side);
        loop {
            if u64::from(width) * u64::from(height) >= goal {
                let mut page = Page::new(width, height);
                let fits = sizes.clone().all(|(w, h)| page.place(w, h).is_some());
                if fits || (width, height) == (side, side) {
                    // Spare room is for small text, not for large images.
                    if fits && width * height >= LARGE {
                        height = page.end().max(min.div_ceil(width)).min(side);
                    }
                    return Page::new(width, height);
                }
            }
            if height < side && (height <= width || width == side) {
                height = (height * 2).min(side);
            } else {
                width = (width * 2).min(side);
            }
        }
    }
    /// Arrange only the tiles that are still shown on new pages.
    fn pack(&self, others: bool) -> Result<Packed, Full> {
        let kept = self.kept(others);
        let mut keys: Vec<_> = self
            .entries
            .iter()
            .filter(|(_, e)| kept.contains(&e.frame))
            // Other windows may have dropped images since they were drawn.
            .filter(|(_, e)| e.frame == self.frame || e.image.strong_count() > 0)
            .map(|(key, e)| (*key, e.part[2], e.part[3]))
            .collect();
        keys.sort_unstable_by_key(|&(key, _, h)| (std::cmp::Reverse(h), key));
        let mut pages: Vec<Page> = Vec::new();
        let mut places = Vec::with_capacity(keys.len());
        for (i, &(key, w, h)) in keys.iter().enumerate() {
            let place = |pages: &mut Vec<Page>| {
                let mut pages = pages.iter_mut().enumerate();
                pages.find_map(|(n, p)| p.place(w, h).map(|(x, y)| (key, n, x, y)))
            };
            let found = place(&mut pages);
            let found = match found {
                None if pages.len() == PAGES => return Err(Full),
                None => {
                    let rest = keys[i..].iter().map(|k| (k.1, k.2));
                    pages.push(Self::sized(self.side, rest, 0));
                    place(&mut pages)
                }
                found => found,
            };
            places.push(found.ok_or(Full)?);
        }
        Ok((pages, places))
    }
    fn adopt(&mut self, (pages, places): Packed) {
        self.pages = pages;
        for page in &mut self.pages {
            self.next += 1;
            page.id = self.next;
        }
        self.fresh.clear();
        let mut old = std::mem::take(&mut self.entries);
        for (key, page, x, y) in places {
            if let Some(mut e) = old.remove(&key) {
                (e.page, e.x, e.y) = (page, x, y);
                self.entries.insert(key, e);
                self.fresh.push(key);
            }
        }
    }
    /// Texels to write before drawing. The scene holds its images. Those that
    /// other windows dropped in the meantime will never be shown again.
    pub fn uploads(&self) -> impl Iterator<Item = Upload> {
        self.fresh.iter().filter_map(|key| {
            let e = &self.entries[key];
            Some(Upload {
                image: e.image.upgrade()?,
                part: e.part,
                page: e.page,
                x: e.x,
                y: e.y,
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Data;

    fn image(w: u32, h: u32) -> Arc<Pixels> {
        let data = Data::Mask(vec![0; (w * h) as usize]);
        Arc::new(Pixels::new(w, h, data).unwrap())
    }
    /// Draw one frame and return the uploaded texels.
    fn frame<'a>(s: &mut Sheet, images: impl IntoIterator<Item = &'a Arc<Pixels>>) -> u32 {
        frame_of(s, 0, images)
    }
    fn frame_of<'a>(
        s: &mut Sheet,
        view: u64,
        images: impl IntoIterator<Item = &'a Arc<Pixels>>,
    ) -> u32 {
        s.begin(view);
        let mut shown = Vec::new();
        for im in images {
            let (w, h) = (im.width, im.height);
            for (tile, part) in Sheet::tiles(s.side, (w, h), [0., 0., w as f32, h as f32]) {
                s.want(im, tile, part);
                shown.push((im, tile));
            }
        }
        s.commit().unwrap();
        check(s);
        assert!(shown.iter().all(|(im, t)| s.find(im, *t).0 < s.pages.len()));
        s.uploads().map(|u| u.part[2] * u.part[3]).sum()
    }
    /// No two entries overlap and the shelves account for all of them.
    fn check(s: &Sheet) {
        for (n, page) in s.pages.iter().enumerate() {
            let mut taken = vec![false; (page.width * page.height) as usize];
            for e in s.entries.values().filter(|e| e.page == n) {
                for y in e.y..e.y + e.part[3] {
                    let row = (y * page.width + e.x) as usize;
                    for t in &mut taken[row..row + e.part[2] as usize] {
                        assert!(!std::mem::replace(t, true), "overlap");
                    }
                }
            }
            let used: u32 = page.shelves.iter().map(|s| s.used).sum();
            assert_eq!(
                used as usize,
                s.entries.values().filter(|e| e.page == n).count()
            );
            let mut y = 0;
            for shelf in &page.shelves {
                assert_eq!(shelf.y, y);
                y += shelf.h;
                let mut x = 0;
                for (i, &(start, w)) in shelf.free.iter().enumerate() {
                    assert!(w > 0 && (start > x || i == 0) && start + w <= page.width);
                    x = start + w;
                }
            }
            assert!(y <= page.height);
        }
    }

    #[test]
    fn repacking_invalidates_only_moved_images() {
        let (a, b, c) = (image(4, 4), image(4, 4), image(4, 4));
        let mut s = Sheet::new(SIDE);
        for (images, texels) in [
            (vec![&a, &a, &b], 32),
            (vec![&a, &b], 0),
            (vec![&a, &c], 16),
            // Neither order nor a frame of absence moves an image.
            (vec![&c, &b, &a], 0),
        ] {
            assert_eq!(frame(&mut s, images), texels);
        }
        assert_eq!(Arc::strong_count(&a), 1);
    }
    #[test]
    fn windows_do_not_displace_each_other() {
        let mut s = Sheet::new(64);
        let own = |n: usize| (0..n).map(|_| image(16, 16)).collect::<Vec<_>>();
        let (a, b, shared) = (own(15), own(15), image(8, 8));
        assert_eq!(frame_of(&mut s, 1, a.iter().chain([&shared])), 3904);
        assert_eq!(frame_of(&mut s, 2, b.iter().chain([&shared])), 3840);
        // New images take the place of idle ones, never of the other window.
        for _ in 0..50 {
            assert_eq!(frame_of(&mut s, 2, &own(8)), 2048);
            assert_eq!(frame_of(&mut s, 1, &a), 0);
        }
        assert!(s.pages.len() < PAGES);
        // A scene that needs every page gets them.
        let all = own(4 * 16);
        assert_eq!(frame_of(&mut s, 2, &all), 4 * 4096);
        assert_eq!(frame_of(&mut s, 1, &a), 3840);
        // Images of closed windows are idle.
        s.leave(2);
        assert_eq!(frame_of(&mut s, 3, &own(3 * 16)), 3 * 4096);
        assert_eq!(frame_of(&mut s, 1, &a), 0);
    }
    #[test]
    fn shrinking_keeps_the_images_of_all_windows() {
        let mut s = Sheet::new(SIDE);
        let (a, b, large) = (image(40, 40), image(30, 30), image(2048, 2048));
        frame_of(&mut s, 1, [&a]);
        frame_of(&mut s, 2, [&large]);
        // The large image is still shown by the other window.
        assert_eq!(frame_of(&mut s, 1, [&a]), 0);
        assert_eq!(frame_of(&mut s, 2, [&large]), 0);
        // Moving to a smaller page uploads the images of both.
        assert_eq!(frame_of(&mut s, 2, [&b]), 1600 + 900);
        assert!(Sheet::capacity(&s.pages) < LARGE);
        assert_eq!(frame_of(&mut s, 1, [&a]), 0);
    }
    #[test]
    fn endless_scrolling_reuses_space_without_moving_images() {
        let mut s = Sheet::new(SIDE);
        let mut rows: std::collections::VecDeque<_> = (0..40)
            .map(|i| {
                (0..8)
                    .map(|c| image(60 + (i * c) % 37, 19))
                    .collect::<Vec<_>>()
            })
            .collect();
        frame(&mut s, rows.iter().flatten());
        for i in 0..2000 {
            rows.pop_front();
            rows.push_back((0..8).map(|c| image(60 + (i * c) % 37, 19)).collect());
            let new: u32 = rows[39].iter().map(|im| im.width * im.height).sum();
            assert_eq!(frame(&mut s, rows.iter().flatten()), new, "row {i}");
        }
        assert!(s.next <= 3, "{} pages were created", s.next);
        assert!(Sheet::capacity(&s.pages) <= 2 * LARGE);
    }
    #[test]
    fn scenes_beyond_one_page_use_more_until_the_budget() {
        let mut s = Sheet::new(256);
        let images: Vec<_> = (0..16).map(|_| image(128, 128)).collect();
        assert_eq!(frame(&mut s, &images), 4 * 256 * 256);
        assert_eq!(s.pages.len(), 4);
        assert_eq!(frame(&mut s, &images), 0);
        s.begin(0);
        for im in images.iter().chain([&image(1, 1)]) {
            s.want(im, 0, [0, 0, im.width, im.height]);
        }
        assert!(s.commit().is_err());
        // The failed scene leaves nothing behind.
        assert_eq!(frame(&mut s, &images[..2]), 2 * 128 * 128);
    }
    #[test]
    fn images_larger_than_a_page_are_split_with_a_border() {
        let mut s = Sheet::new(256);
        let im = image(1000, 300);
        let all: Vec<_> = Sheet::tiles(256, (1000, 300), [0., 0., 1000., 300.]).collect();
        assert_eq!(all.len(), 8);
        assert_eq!(all[5], (5, [254, 254, 254, 46]));
        assert_eq!(all.iter().map(|t| t.1[2] * t.1[3]).sum::<u32>(), 300_000);
        // Only visible parts take space.
        let part: Vec<_> = Sheet::tiles(256, (1000, 300), [300., 10., 400., 20.]).collect();
        assert_eq!(part, [(1, [254, 0, 254, 254])]);
        s.begin(0);
        s.want(&im, 1, part[0].1);
        s.commit().unwrap();
        assert_eq!(s.find(&im, 1).3, [253, 0, 256, 255]);
        assert_eq!(Sheet::tiles(256, (256, 1), [0., 0., 256., 1.]).count(), 1);
    }
    #[test]
    fn mixed_sizes_fragment_without_overlap() {
        let mut s = Sheet::new(512);
        let mut seed = 7u32;
        let mut random = |n: u32| {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            seed % n
        };
        let mut live: Vec<Arc<Pixels>> = Vec::new();
        for _ in 0..400 {
            live.retain(|_| random(4) > 0);
            while live.len() < 60 {
                live.push(image(1 + random(90), 1 + random(70)));
            }
            frame(&mut s, &live);
        }
    }
    #[test]
    fn large_sheets_shrink_and_alternation_settles() {
        let (large, small) = (image(1024, 1024), image(8, 6));
        let mut s = Sheet::new(SIDE);
        frame(&mut s, [&large]);
        assert_eq!(Sheet::capacity(&s.pages), LARGE);
        assert_eq!(frame(&mut s, [&small]), 48);
        assert!(Sheet::capacity(&s.pages) < LARGE / 8);
        for pattern in [vec![&large, &small], vec![&large, &small, &small]] {
            let before = s.next;
            for im in pattern.into_iter().cycle().take(300) {
                frame(&mut s, [im]);
            }
            assert!(s.next - before <= 6, "{}", s.next - before);
        }
        for _ in 0..17 {
            frame(&mut s, [&small]);
        }
        assert!(Sheet::capacity(&s.pages) < LARGE / 8);
    }
}
