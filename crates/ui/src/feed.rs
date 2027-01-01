//! Scroll area with many rows whose heights follow from their content.
use super::{arrange::Steady, *};
use std::collections::HashSet;

/// Rows of any height, such as the messages of a conversation. Only those near
/// the visible part exist as controls. Each is a group that the application
/// fills, and its height comes from the layout of what is inside. Rows that
/// were never shown count with the average height until then.
///
/// What the user reads stays in place while rows are added, removed or resized
/// above it. With [`set_follow`](Self::set_follow) the end stays in view.
///
/// Call [`update`](Self::update) after [`set_rows`](Self::set_rows) and for
/// every [`Event::Scrolled`]. Lists, tables and further feeds do not work
/// inside of rows. For rows of one height [`VirtualList`] is cheaper.
///
/// ```
/// # use nativyra_ui::*;
/// # let mut ui = Ui::default();
/// let messages = ["Hello", "How are you?"];
/// let mut feed = Feed::new(&mut ui, None, Layout::column(8.)).unwrap();
/// feed.set_rows(&mut ui, [0, 1]);
/// let fill = |ui: &mut Ui, row: Id, key: u64| {
///     ui.build(row, |b| b.rich_text(messages[key as usize], vec![]).id());
/// };
/// feed.update(&mut ui, fill);
/// ui.layout(&mut Text::default(), Viewport::new(300, 200, 1.).unwrap());
/// while let Some(event) = ui.next_event() {
///     if event == Event::Scrolled(feed.area()) {
///         feed.update(&mut ui, fill);
///     }
/// }
/// assert!(feed.row(1).is_some());
/// ```
pub struct Feed {
    area: Id,
    keys: Vec<u64>,
    /// In the order of `keys`.
    heights: Vec<Option<f32>>,
    /// Rows that exist, in order.
    shown: Vec<(u64, Id)>,
    /// Hold the place of rows that do not exist.
    spacers: Vec<Id>,
    /// Scroll to this row with the next update.
    target: Option<u64>,
}
/// Height of rows before any was shown.
const GUESS: f32 = 60.;

impl Feed {
    /// The layout is that of the scroll area. Its padding and vertical gap
    /// apply to the rows. None for an unusable parent or layout.
    pub fn new(ui: &mut Ui, parent: Option<Id>, layout: Layout) -> Option<Self> {
        let area = ui.group(Rect::default());
        let layout = Layout {
            display: Display::Column,
            scroll: true,
            ..layout
        };
        if parent.is_some() && !ui.set_parent(area, parent) || !ui.set_layout(area, Some(layout)) {
            ui.remove(area);
            return None;
        }
        ui.set_kind(area, Kind::List);
        *ui.steady_mut(area)? = Some(Steady::new());
        Some(Self {
            area,
            keys: Vec::new(),
            heights: Vec::new(),
            shown: Vec::new(),
            spacers: Vec::new(),
            target: None,
        })
    }
    /// The scroll area. Removing it disposes of everything.
    pub fn area(&self) -> Id {
        self.area
    }
    /// Group of a row that exists at the moment.
    pub fn row(&self, key: u64) -> Option<Id> {
        self.shown.iter().find(|r| r.0 == key).map(|r| r.1)
    }
    /// Rows that exist at the moment, in order.
    pub fn rows(&self) -> impl Iterator<Item = (u64, Id)> + '_ {
        self.shown.iter().copied()
    }
    /// The row that a control belongs to.
    pub fn key_of(&self, ui: &Ui, id: Id) -> Option<u64> {
        let mut path = ui.path(id);
        path.find_map(|id| Some(self.shown.iter().find(|r| r.1 == id)?.0))
    }
    /// Stay at the end when the content grows, as long as the user has not
    /// scrolled away from it.
    pub fn set_follow(&mut self, ui: &mut Ui, follow: bool) {
        if let Some(Some(steady)) = ui.steady_mut(self.area) {
            steady.follow = follow;
        }
    }
    /// Whether the end was in view at the last layout.
    pub fn at_end(&self, ui: &mut Ui) -> bool {
        matches!(ui.steady_mut(self.area), Some(Some(s)) if s.at_end)
    }
    /// Show the end with the next [`update`](Self::update).
    pub fn scroll_to_end(&mut self, ui: &mut Ui) {
        self.target = None;
        let offset = ui.scroll_offset(self.area).unwrap_or(0.);
        if let Some(Some(steady)) = ui.steady_mut(self.area) {
            (steady.at_end, steady.offset) = (true, offset);
            // Without following, there is nothing to hold on to either.
            steady.rows.iter_mut().for_each(|r| r.1 = None);
        }
        ui.scroll_to(self.area, f64::from(f32::MAX));
        ui.events.push(Event::Scrolled(self.area));
    }
    /// Show a row at the top, as far as there is enough below it, with the
    /// next [`update`](Self::update). Returns false for an unknown row.
    pub fn scroll_to(&mut self, ui: &mut Ui, key: u64) -> bool {
        if !self.keys.contains(&key) {
            return false;
        }
        self.target = Some(key);
        ui.events.push(Event::Scrolled(self.area));
        true
    }
    /// Scroll by a key that no focused control needed.
    pub fn key(&self, ui: &mut Ui, key: Press) -> bool {
        let view = ui.bounds(self.area).map_or(0., |r| f64::from(r.h));
        let offset = ui.scroll_offset(self.area).unwrap_or(0.);
        let to = match key {
            Press::PageUp => offset - view * 0.9,
            Press::PageDown => offset + view * 0.9,
            Press::Home => 0.,
            Press::End => f64::from(f32::MAX),
            _ => return false,
        };
        ui.scroll_to(self.area, to)
    }
    /// All rows in order, each with a key of its own. Rows that were there
    /// before keep their controls and height. Returns false when a key is
    /// repeated, which changes nothing.
    pub fn set_rows(&mut self, ui: &mut Ui, keys: impl IntoIterator<Item = u64>) -> bool {
        let keys: Vec<u64> = keys.into_iter().collect();
        if keys == self.keys {
            return true;
        }
        let mut all = HashSet::with_capacity(keys.len());
        if !keys.iter().all(|&key| all.insert(key)) {
            return false;
        }
        self.measure(ui);
        let old: HashMap<u64, f32> = (self.keys.iter().zip(&self.heights))
            .filter_map(|(&key, &height)| Some((key, height?)))
            .collect();
        self.heights = keys.iter().map(|key| old.get(key).copied()).collect();
        self.shown.retain(|&(key, id)| {
            let kept = all.contains(&key);
            if !kept {
                ui.remove(id);
            }
            kept
        });
        self.keys = keys;
        true
    }
    /// Forget the controls of a row, so that the next update fills it anew.
    /// Changing what is inside directly is cheaper and keeps a selection.
    pub fn refresh(&mut self, ui: &mut Ui, key: u64) {
        self.measure(ui);
        if let Some(i) = self.shown.iter().position(|r| r.0 == key) {
            ui.remove(self.shown.remove(i).1);
        }
    }
    /// Heights that the last layout gave to rows.
    fn measure(&mut self, ui: &Ui) {
        if self.shown.is_empty() {
            return;
        }
        let shown: HashMap<u64, Id> = self.shown.iter().copied().collect();
        for (key, height) in self.keys.iter().zip(&mut self.heights) {
            if let Some(&id) = shown.get(key)
                && let Some(r) = ui.bounds(id).filter(|r| r.valid())
            {
                *height = Some(r.h);
            }
        }
    }
    /// Create the rows that came near the visible part and remove others.
    /// `fill` gets the empty group of a new row, which arranges its content in
    /// a column, and the key. Rows with the focus or a pressed control stay.
    /// Takes time in proportion to the number of all rows, about a tenth of a
    /// millisecond for 10,000. Returns whether anything changed.
    pub fn update(&mut self, ui: &mut Ui, mut fill: impl FnMut(&mut Ui, Id, u64)) -> bool {
        let Some(area) = ui.slot(self.area) else {
            return false;
        };
        let Some(layout) = ui.layout_of(self.area) else {
            return false;
        };
        let view = f64::from(ui.bounds(self.area).map_or(0., |r| r.h));
        if view <= 0. {
            // The first layout reports its place.
            return false;
        }
        self.measure(ui);
        let (sum, known) = (self.heights.iter().flatten())
            .fold((0., 0u32), |(sum, n), &h| (sum + f64::from(h), n + 1));
        let guess = if known > 0 {
            (sum / f64::from(known)).round()
        } else {
            GUESS.into()
        };
        let gap = f64::from(layout.gap.1);
        let height = |h: Option<f32>| h.map_or(guess, f64::from);
        // Top edges, and the end of everything.
        let mut tops = Vec::with_capacity(self.keys.len() + 1);
        let mut end = f64::from(layout.padding.top);
        for &h in &self.heights {
            tops.push(end);
            end += height(h) + gap;
        }
        let total = end - gap + f64::from(layout.padding.bottom);

        let target = self.target.take();
        let target = target.and_then(|key| self.keys.iter().position(|&k| k == key));
        let now = ui.scroll_offset(self.area).unwrap_or(0.);
        let Some(Some(steady)) = ui.steady_mut(self.area) else {
            return false;
        };
        // Scrolled since the last layout.
        let by = now - steady.offset;
        let places: HashMap<Id, (f32, f32)> = (steady.rows.iter())
            .filter_map(|&(id, place)| Some((id, place?)))
            .collect();
        let offset = if let Some(i) = target {
            tops[i].min(total - view)
        } else if steady.follow && steady.at_end && by > -0.5 {
            total - view
        } else {
            // `tops` and the layout differ while heights become known. What
            // counts is where a row is on screen.
            let place = |&(key, id): &(u64, Id)| Some((key, *places.get(&id)?));
            let mut rows = self.shown.iter().filter_map(place);
            let seen = rows.clone().find(|r| f64::from(r.1.1) > by);
            let seen = seen.or_else(|| rows.next_back());
            let found = seen.and_then(|(key, (top, _))| {
                let i = self.keys.iter().position(|&k| k == key)?;
                Some(tops[i] - f64::from(top) + by)
            });
            found.unwrap_or(now).min(total - view)
        }
        .max(0.);
        // One more view on both sides, so that scrolling and the Tab key find
        // something there.
        let first = tops.partition_point(|&top| top < offset - view);
        let first = first.saturating_sub(1);
        let last = tops.partition_point(|&top| top < offset + 2. * view);
        let pinned = [ui.focused(), ui.pressed()].map(|id| self.key_of(ui, id?));
        let wanted: Vec<bool> = (self.keys.iter().enumerate())
            .map(|(i, &key)| {
                (first..last).contains(&i) || pinned.contains(&Some(key)) || target == Some(i)
            })
            .collect();
        let mut old: HashMap<u64, Id> = self.shown.iter().copied().collect();
        let mut new = Vec::new();
        let mut shown = Vec::with_capacity(last - first + 2);
        // Spacers and rows from top to bottom.
        let mut order = Vec::new();
        let mut used = 0;
        let mut space = None::<f64>;
        for i in 0..=self.keys.len() {
            if i < self.keys.len() && !wanted[i] {
                let h = height(self.heights[i]);
                space = Some(space.map_or(h, |s| s + gap + h));
                continue;
            }
            if let Some(h) = space.take() {
                let id = self.spacer(ui, used, h as f32);
                used += 1;
                order.extend(id.and_then(|id| ui.slot(id)));
            }
            let Some(&key) = self.keys.get(i) else { break };
            let id = old.remove(&key).unwrap_or_else(|| {
                let id = ui.group(Rect::default());
                ui.set_parent(id, Some(self.area));
                let row = Layout {
                    shrink: 0.,
                    ..Layout::column(0.)
                };
                ui.set_layout(id, Some(row));
                ui.set_kind(id, Kind::Row { selected: false });
                new.push((id, key));
                id
            });
            ui.set_position_in_set(id, i);
            order.extend(ui.slot(id));
            shown.push((key, id));
        }
        for &id in self.spacers.get(used..).unwrap_or_default() {
            ui.set_hidden(id, true);
        }
        let changed = !new.is_empty() || !old.is_empty() || target.is_some();
        for id in old.into_values() {
            ui.remove(id);
        }
        ui.set_size_of_set(self.area, self.keys.len());
        self.shown = shown;
        let target = target.and_then(|i| self.row(self.keys[i]));
        let survives = |r: &(u64, Id)| places.contains_key(&r.1);
        let jumped = target.is_none() && !self.shown.iter().any(survives);
        let rows: Vec<_> = (self.shown.iter())
            .map(|&(key, id)| {
                let place = if let Some(target) = target {
                    (id == target).then_some((0., f32::MAX))
                } else if jumped {
                    // Nothing is left to hold on to but the plan.
                    let i = self.keys.iter().position(|&k| k == key);
                    i.map(|i| {
                        let top = tops[i] - offset + by;
                        (top as f32, (top + height(self.heights[i])) as f32)
                    })
                } else {
                    places.get(&id).copied()
                };
                (id, place)
            })
            .collect();
        if let Some(Some(steady)) = ui.steady_mut(self.area) {
            steady.rows = rows;
            if target.is_some() {
                (steady.at_end, steady.offset) = (false, now);
            }
        }
        for (id, key) in new {
            fill(ui, id, key);
        }
        if ui.controls.gather(area, &order) {
            ui.reordered(area);
        }
        changed
    }
    fn spacer(&mut self, ui: &mut Ui, index: usize, height: f32) -> Option<Id> {
        let id = match self.spacers.get(index) {
            Some(&id) => id,
            None => {
                let id = ui.group(Rect::default());
                ui.set_parent(id, Some(self.area));
                ui.set_kind(id, Kind::Plain);
                self.spacers.push(id);
                id
            }
        };
        let layout = Layout {
            height: Length::Px(height),
            shrink: 0.,
            ..Default::default()
        };
        if ui.layout_of(id).as_ref() != Some(&layout) {
            ui.set_layout(id, Some(layout));
        }
        ui.set_hidden(id, false);
        Some(id)
    }
}
