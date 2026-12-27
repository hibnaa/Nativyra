//! Images, icons and what surrounds a control: border, gradient and shadow.
use super::{widget::Widget, *};
use std::sync::Arc;

/// Pixels of a [`Piece`] or control. Two pictures are equal when they are the
/// same allocation, which is all that repainting needs to know.
#[derive(Clone, Debug)]
pub struct Picture(pub Arc<Image>);
impl PartialEq for Picture {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}
impl From<Arc<Image>> for Picture {
    fn from(image: Arc<Image>) -> Self {
        Self(image)
    }
}
impl From<Image> for Picture {
    fn from(image: Image) -> Self {
        Self(Arc::new(image))
    }
}

/// How an image fills a control of another shape. It is never distorted.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Fit {
    /// Show all of it.
    #[default]
    Contain,
    /// Fill the control and cut off what is left over.
    Cover,
}
impl Fit {
    fn place(self, (w, h): (u32, u32), r: Rect) -> Rect {
        let (w, h) = (w as f32, h as f32);
        let (x, y) = (r.w / w, r.h / h);
        let scale = match self {
            Self::Contain => x.min(y),
            Self::Cover => x.max(y),
        };
        let (w, h) = (w * scale, h * scale);
        Rect::new(r.x + (r.w - w) * 0.5, r.y + (r.h - h) * 0.5, w, h)
    }
}

/// Soft shadow behind a control, in logical pixels. It is cut off at the
/// bounds of the parent.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shadow {
    /// Distance over which it fades out.
    pub blur: f32,
    /// Not mirrored in a right-to-left interface.
    pub offset: (f32, f32),
    pub paint: Paint,
}
/// Background from one color to another.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gradient {
    pub from: Paint,
    pub to: Paint,
    /// Downwards instead of in reading direction.
    pub vertical: bool,
}
/// Decoration of a control, see [`Ui::set_look`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Look {
    /// Rounded corners, instead of those of the panel or theme.
    pub radius: Option<f32>,
    /// Width and color of a line inside the edge.
    pub border: Option<(f32, Paint)>,
    /// Replaces the background of panels and buttons.
    pub gradient: Option<Gradient>,
    pub shadow: Option<Shadow>,
}
impl Look {
    fn valid(&self) -> bool {
        let size = |v: f32| v.is_finite() && v >= 0.;
        self.radius.is_none_or(size)
            && self.border.is_none_or(|b| size(b.0))
            && self
                .shadow
                .is_none_or(|s| size(s.blur) && s.offset.0.is_finite() && s.offset.1.is_finite())
    }
}

/// Space between the icon and text of a button.
const SPACE: f32 = 6.;

impl Ui {
    /// Decorate a panel, button, label or image. Other controls only get the
    /// shadow. Returns false when nothing changed or a size is not usable.
    ///
    /// ```
    /// # use nativyra_ui::*;
    /// # let mut ui = Ui::default();
    /// let card = ui.panel(Rect::new(20., 20., 200., 90.), Paint(Ink::Surface, 255), 8.);
    /// ui.set_look(card, Look {
    ///     border: Some((1., Paint(Ink::Foreground, 40))),
    ///     shadow: Some(Shadow {
    ///         blur: 12.,
    ///         offset: (0., 4.),
    ///         paint: Paint(Ink::Rgb(0), 90),
    ///     }),
    ///     ..Default::default()
    /// });
    /// ```
    pub fn set_look(&mut self, id: Id, look: Look) -> bool {
        let Some(slot) = self.slot(id).filter(|_| look.valid()) else {
            return false;
        };
        let look = (look != Look::default()).then_some(look);
        if self.controls.content(slot).look.as_deref() == look.as_ref() {
            return false;
        }
        // The old shadow has to go as well.
        self.mark(id);
        self.controls.content_mut(slot).look = look.map(Box::new);
        self.mark(id);
        true
    }
    pub fn look(&self, id: Id) -> Option<Look> {
        let c = self.controls.content(self.slot(id)?);
        Some(c.look.as_deref().copied().unwrap_or_default())
    }
    /// Everything that a control paints when it is at `r`.
    pub(super) fn extent(&self, slot: Slot, r: Rect) -> Rect {
        let look = self.controls.content(slot).look.as_deref();
        let Some(shadow) = look.and_then(|l| l.shadow).filter(|_| r.valid()) else {
            return r;
        };
        let (dx, dy) = shadow.offset;
        let (x, y) = (
            r.x.min(r.x + dx - shadow.blur),
            r.y.min(r.y + dy - shadow.blur),
        );
        let right = (r.x + r.w).max(r.x + r.w + dx + shadow.blur);
        let bottom = (r.y + r.h).max(r.y + r.h + dy + shadow.blur);
        Rect::new(x, y, right - x, bottom - y)
    }
    pub(super) fn draw_shadow(&self, item: &Painted, t: &Theme, scene: &mut Scene, s: f32) {
        let c = self.controls.content(item.slot);
        let Some(shadow) = c.look.as_deref().and_then(|l| l.shadow) else {
            return;
        };
        let mut r = self.controls.node(item.slot).rect;
        (r.x, r.y) = (r.x + shadow.offset.0, r.y + shadow.offset.1);
        let radius = self.corner(c, t) * s;
        let color = item.dim(shadow.paint.resolve(t));
        scene.shadow(r.scale(s), radius, shadow.blur * s, color, item.around);
    }
    /// Logical radius of the corners of a control.
    pub(super) fn corner(&self, c: &Control, t: &Theme) -> f32 {
        let own = c.look.as_deref().and_then(|l| l.radius);
        own.or(c.panel.map(|p| p.1))
            .or(c.button.map(|_| t.radius))
            .unwrap_or(0.)
    }
    /// Returns whether there is a gradient, which is the whole background.
    pub(super) fn draw_gradient(
        &self,
        item: &Painted,
        t: &Theme,
        scene: &mut Scene,
        r: Rect,
        radius: f32,
    ) -> bool {
        let c = self.controls.content(item.slot);
        let Some(g) = c.look.as_deref().and_then(|l| l.gradient) else {
            return false;
        };
        self.gradient(scene, r, radius, item, t, g);
        true
    }
    fn gradient(
        &self,
        scene: &mut Scene,
        r: Rect,
        radius: f32,
        item: &Painted,
        t: &Theme,
        g: Gradient,
    ) {
        let (mut from, mut to) = (item.dim(g.from.resolve(t)), item.dim(g.to.resolve(t)));
        if self.mirrored() && !g.vertical {
            std::mem::swap(&mut from, &mut to);
        }
        scene.gradient(r, radius, from, to, g.vertical, item.clip);
    }
    pub(super) fn draw_border(&self, item: &Painted, t: &Theme, scene: &mut Scene, s: f32) {
        let c = self.controls.content(item.slot);
        if let Some((width, paint)) = c.look.as_deref().and_then(|l| l.border) {
            let r = self.controls.node(item.slot).rect.scale(s);
            let (radius, color) = (self.corner(c, t) * s, item.dim(paint.resolve(t)));
            scene.border(r, radius, width * s, color, item.clip);
        }
    }
    /// Pieces other than areas and text.
    pub(super) fn draw_shape(
        &self,
        item: &Painted,
        piece: &Piece,
        t: &Theme,
        scene: &mut Scene,
        s: f32,
    ) {
        let bounds = self.controls.node(item.slot).rect;
        let place = |r: Rect| self.inside(bounds, r).scale(s);
        let point = |(x, y): (f32, f32)| {
            let r = place(Rect::new(x, y, 0., 0.));
            (r.x, r.y)
        };
        let color = |paint: &Paint| item.dim(paint.resolve(t));
        let clip = item.clip;
        match piece {
            Piece::Image {
                rect,
                image,
                radius,
                tint,
            } => {
                let image = image.0.clone();
                let image = tint.map_or(image.clone(), |p| Arc::new(image.tinted(p.resolve(t))));
                let opacity = if item.enabled { 1. } else { 0.4 };
                scene.image(place(*rect), image, radius * s, opacity, clip);
            }
            Piece::Border {
                rect,
                radius,
                width,
                paint,
            } => scene.border(place(*rect), radius * s, width * s, color(paint), clip),
            Piece::Gradient {
                rect,
                radius,
                gradient,
            } => self.gradient(scene, place(*rect), radius * s, item, t, *gradient),
            Piece::Shadow {
                rect,
                radius,
                blur,
                paint,
            } => scene.shadow(place(*rect), radius * s, blur * s, color(paint), clip),
            Piece::Line {
                from,
                to,
                width,
                paint,
            } => scene.line(point(*from), point(*to), width * s, color(paint), clip),
            Piece::Polygon { points, paint } => {
                let points: Vec<_> = points.iter().map(|&p| point(p)).collect();
                scene.polygon(&points, color(paint), clip);
            }
            Piece::Fill { .. } | Piece::Text { .. } => {}
        }
    }

    /// Picture with a name for assistive technology. An empty name marks
    /// decoration, which is not announced. In a layout a pixel of the image is
    /// one logical pixel, unless a width or height is set.
    ///
    /// ```
    /// # use nativyra_ui::*;
    /// # let mut ui = Ui::default();
    /// let pixels = vec![[255, 0, 0, 255]; 16 * 16];
    /// let logo = ui.image(Image::new(16, 16, pixels).unwrap(), "Red square");
    /// ui.set_bounds(logo, Rect::new(0., 0., 64., 64.));
    /// ```
    pub fn image(&mut self, image: impl Into<Picture>, name: impl Into<String>) -> Id {
        let id = self.label("", 14., Align::Start);
        self.set_name(id, name);
        if let Some(c) = self.control_mut(id) {
            c.widget = Some(Box::new(Widget::Picture {
                image: image.into(),
                fit: Fit::Contain,
                tint: None,
            }));
        }
        id
    }
    /// Show other pixels in an [`image`](Self::image).
    pub fn set_image(&mut self, id: Id, new: impl Into<Picture>) -> bool {
        let new = new.into();
        let Some(Widget::Picture { image, .. }) = self.state_mut(id) else {
            return false;
        };
        if *image == new {
            return false;
        }
        let resized = image.0.size() != new.0.size();
        *image = new;
        self.mark(id);
        if resized {
            self.resized(id);
        }
        true
    }
    /// How an [`image`](Self::image) fills its bounds, and a color for images
    /// made with [`Image::mask`].
    pub fn set_image_style(&mut self, id: Id, new: Fit, color: Option<Paint>) -> bool {
        let Some(Widget::Picture { fit, tint, .. }) = self.state_mut(id) else {
            return false;
        };
        if (*fit, *tint) == (new, color) {
            return false;
        }
        (*fit, *tint) = (new, color);
        self.mark(id);
        true
    }
    pub(super) fn draw_picture(&self, item: &Painted, t: &Theme, scene: &mut Scene, s: f32) {
        let c = self.controls.content(item.slot);
        let Some(Widget::Picture { image, fit, tint }) = c.widget.as_deref() else {
            return;
        };
        let r = self.controls.node(item.slot).rect.scale(s);
        let radius = self.corner(c, t) * s;
        self.draw_gradient(item, t, scene, r, radius);
        let color = tint.map(|p| p.resolve(t));
        let image = color.map_or(image.0.clone(), |c| Arc::new(image.0.tinted(c)));
        let opacity = if item.enabled { 1. } else { 0.4 };
        let place = fit.place(image.size(), r);
        // Only corners of the picture itself can be rounded.
        let radius = if *fit == Fit::Contain { radius } else { 0. };
        scene.image(place, image, radius, opacity, item.clip);
        self.draw_border(item, t, scene, s);
    }

    /// Button that shows only an icon. The name is for assistive technology,
    /// and for the tooltip as well, unless another one is set.
    ///
    /// ```
    /// # use nativyra_ui::*;
    /// # let mut ui = Ui::default();
    /// // Coverage of a small icon, drawn in the color of the text.
    /// let icon = Image::mask(2, 2, vec![255, 0, 0, 255], [0; 4]).unwrap();
    /// let close = ui.icon_button(icon, "Close", Style::Flat);
    /// ```
    pub fn icon_button(
        &mut self,
        icon: impl Into<Picture>,
        name: impl Into<String>,
        style: Style,
    ) -> Id {
        let (id, name) = (self.button("", style), name.into());
        self.set_tooltip(id, name.as_str());
        self.set_name(id, name);
        self.set_icon(id, Some(icon.into()), 18.);
        id
    }
    /// Icon of a button, before its text and as large as `size` logical
    /// pixels. Images made with [`Image::mask`] get the color of the text.
    pub fn set_icon(&mut self, id: Id, icon: Option<Picture>, size: f32) -> bool {
        let Some(c) = self.control_mut(id) else {
            return false;
        };
        let icon = icon.map(|i| (i, size));
        if c.button.is_none() || !(size > 0. && size.is_finite()) || c.icon == icon {
            return false;
        }
        c.icon = icon;
        self.mark(id);
        self.resized(id);
        true
    }
    /// Room that the icon of a button takes from its text.
    pub(super) fn icon_room(c: &Control) -> f32 {
        let space = if c.text.is_empty() { 0. } else { SPACE };
        c.icon.as_ref().map_or(0., |i| i.1 + space)
    }
    /// Draw at the start of the content, which may be `text` wide.
    pub(super) fn draw_icon(
        &self,
        item: &Painted,
        scene: &mut Scene,
        area: Rect,
        text: f32,
        color: [u8; 4],
        s: f32,
    ) {
        let c = self.controls.content(item.slot);
        let Some((image, size)) = &c.icon else { return };
        let (size, room) = (size * s, Self::icon_room(c) * s);
        let start = area.x + (area.w - room - text) * self.offset(c.align);
        let x = if self.mirrored() {
            start + text + room - size
        } else {
            start
        };
        let r = Rect::new(x, area.y + (area.h - size) * 0.5, size, size);
        let r = Fit::Contain.place(image.0.size(), r);
        let image = Arc::new(image.0.tinted(color));
        scene.image(r, image, 0., 1., item.clip);
    }
}
