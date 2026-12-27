//! How a node of a [`LayoutTree`](crate::LayoutTree) arranges its children and
//! takes its own place.

/// Values beyond this are rejected. They are no screen positions, and their
/// sums and products could stop being numbers.
pub(crate) const LARGEST: f32 = 1e9;
/// Most columns or rows that a grid defines and that one child spans.
pub(crate) const TRACKS: usize = 256;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Length {
    /// From content, or from the parent when it stretches the node.
    #[default]
    Auto,
    Px(f32),
    /// Part of the space inside the parent, 1 for all of it.
    Part(f32),
}
impl From<f32> for Length {
    fn from(px: f32) -> Self {
        Self::Px(px)
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Display {
    /// One after another along the reading direction.
    #[default]
    Row,
    Column,
    /// Cells filled row by row, see [`Layout::columns`].
    Grid,
    /// On top of each other.
    Stack,
}
/// Free space along the direction of a row or column.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Justify {
    #[default]
    Start,
    Center,
    End,
    Between,
    Around,
    Evenly,
}
/// Place of a child inside the space reserved for it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Place {
    /// Fill the space unless the child has a size of its own.
    #[default]
    Stretch,
    Start,
    Center,
    End,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Edges {
    /// Left, or right in a right-to-left layout.
    pub start: f32,
    pub top: f32,
    pub end: f32,
    pub bottom: f32,
}
impl Edges {
    pub const fn all(v: f32) -> Self {
        Self::xy(v, v)
    }
    pub const fn xy(x: f32, y: f32) -> Self {
        Self {
            start: x,
            top: y,
            end: x,
            bottom: y,
        }
    }
}
/// Distances from the parent's edges for a child outside the flow.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Insets {
    pub start: Option<f32>,
    pub top: Option<f32>,
    pub end: Option<f32>,
    pub bottom: Option<f32>,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum GridTrack {
    /// As large as its content.
    #[default]
    Auto,
    Fixed(f32),
    /// Share of the space that the other tracks leave.
    Fraction(f32),
}

/// Start from a constructor and change what differs:
///
/// ```
/// use nativyra_layout::{Layout, Length, Edges};
/// let sidebar = Layout {
///     width: Length::Px(240.),
///     padding: Edges::all(8.),
///     ..Layout::column(6.)
/// };
/// assert_eq!(sidebar.shrink, 1.);
/// ```
#[derive(Clone, Debug, PartialEq)]
pub struct Layout {
    pub display: Display,
    /// Break a row or column that is too long into several. The width of a
    /// column does not take additional ones into account.
    pub wrap: bool,
    /// Between neighbors, horizontally and vertically.
    pub gap: (f32, f32),
    pub padding: Edges,
    pub justify: Justify,
    /// Across the direction of a row or column and vertically in a grid or
    /// stack.
    pub align: Place,
    /// Grid columns, one automatic column when empty.
    pub columns: Vec<GridTrack>,
    /// Grid rows. Further rows are automatic.
    pub rows: Vec<GridTrack>,
    /// Content may be taller than the node, see
    /// [`LayoutTree::set_offset`](crate::LayoutTree::set_offset).
    pub scroll: bool,

    pub width: Length,
    pub height: Length,
    /// Smallest size. Without one, content is not squeezed further than it
    /// allows.
    pub min_width: Option<f32>,
    pub min_height: Option<f32>,
    pub max_width: Option<f32>,
    pub max_height: Option<f32>,
    /// Width divided by height. Gives the size that is not known otherwise,
    /// first the height.
    pub aspect: Option<f32>,
    /// Size along the parent row or column before growing and shrinking.
    /// Automatic uses `width` or `height`.
    pub basis: Length,
    /// Share of the parent's free space.
    pub grow: f32,
    /// Share of missing space, weighted with the size.
    pub shrink: f32,
    /// Overrides `align` of the parent.
    pub align_self: Option<Place>,
    /// Horizontal place in a grid cell or stack.
    pub justify_self: Place,
    /// Columns and rows that a grid child covers.
    pub span: (u16, u16),
    /// Fixed column and row of a grid child, from zero. Children without a
    /// cell do not avoid it.
    pub cell: Option<(u16, u16)>,
    /// Outside the flow, relative to the parent's edges.
    pub absolute: Option<Insets>,
}
impl Default for Layout {
    fn default() -> Self {
        Self {
            display: Display::Row,
            wrap: false,
            gap: (0., 0.),
            padding: Edges::default(),
            justify: Justify::Start,
            align: Place::Stretch,
            columns: Vec::new(),
            rows: Vec::new(),
            scroll: false,
            width: Length::Auto,
            height: Length::Auto,
            min_width: None,
            min_height: None,
            max_width: None,
            max_height: None,
            aspect: None,
            basis: Length::Auto,
            grow: 0.,
            shrink: 1.,
            align_self: None,
            justify_self: Place::Stretch,
            span: (1, 1),
            cell: None,
            absolute: None,
        }
    }
}
impl Layout {
    /// Children beside each other, centered vertically.
    pub fn row(gap: f32) -> Self {
        Self {
            gap: (gap, gap),
            align: Place::Center,
            ..Self::default()
        }
    }
    pub fn column(gap: f32) -> Self {
        Self {
            display: Display::Column,
            gap: (gap, gap),
            ..Self::default()
        }
    }
    pub fn grid(columns: impl Into<Vec<GridTrack>>, gap: f32) -> Self {
        Self {
            display: Display::Grid,
            columns: columns.into(),
            gap: (gap, gap),
            ..Self::default()
        }
    }
    pub fn stack() -> Self {
        Self {
            display: Display::Stack,
            ..Self::default()
        }
    }
    /// Take the free space of the parent row or column.
    pub fn grow() -> Self {
        Self {
            grow: 1.,
            ..Self::default()
        }
    }
    /// Whether every number is finite and makes sense where it is.
    pub fn valid(&self) -> bool {
        let size = |v: f32| (0. ..=LARGEST).contains(&v);
        let length = |l: Length| match l {
            Length::Auto => true,
            Length::Px(v) => size(v),
            Length::Part(v) => (0. ..=100.).contains(&v),
        };
        let track = |t: &GridTrack| match *t {
            GridTrack::Auto => true,
            GridTrack::Fixed(v) => size(v),
            GridTrack::Fraction(v) => (0.001..=1e6).contains(&v),
        };
        let p = self.padding;
        let inset = |v: Option<f32>| v.is_none_or(|v| v.abs() <= LARGEST);
        let cells = 1..=TRACKS as u16;
        [self.gap.0, self.gap.1, p.start, p.top, p.end, p.bottom]
            .into_iter()
            .all(size)
            && [self.width, self.height, self.basis]
                .into_iter()
                .all(length)
            && [
                self.min_width,
                self.min_height,
                self.max_width,
                self.max_height,
            ]
            .into_iter()
            .flatten()
            .all(size)
            && [self.grow, self.shrink]
                .into_iter()
                .all(|v| v == 0. || (0.001..=1e6).contains(&v))
            && self.aspect.is_none_or(|v| (1e-4..=1e4).contains(&v))
            && self.columns.len().max(self.rows.len()) <= TRACKS
            && self.columns.iter().chain(&self.rows).all(track)
            && cells.contains(&self.span.0)
            && cells.contains(&self.span.1)
            && self.cell.is_none_or(|c| usize::from(c.0.max(c.1)) < TRACKS)
            && self
                .absolute
                .is_none_or(|i| inset(i.start) && inset(i.top) && inset(i.end) && inset(i.bottom))
    }
}
