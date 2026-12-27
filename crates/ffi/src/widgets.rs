//! Layout, form controls, pop-ups and events of the synchronous UI.
use super::{
    INVALID, OK,
    ui::{NvResult, Outcome, resolve, with_context, with_text},
};
use nativyra_core::Viewport;
use nativyra_render::Text;
use nativyra_ui::{
    Check, Display, Edges, Event, GridTrack, Id, Justify, Layout, Length, MenuItem, Place, Press,
    Ui,
};
use std::time::Instant;

/// Kinds of `nativyra_v1_ui_text` from 8 on. Lists have one item per line.
pub(super) fn text(ui: &mut Ui, kind: u32, id: u64, text: &str) -> Outcome {
    let lines = matches!(kind, 14..=17 | 19 | 20);
    if !lines && text.contains('\n') {
        return Err(INVALID);
    }
    let items = || text.split('\n').filter(|_| !text.is_empty());
    let created = match (kind, id) {
        (8..=10 | 17 | 19, _) => {
            let target = resolve(ui, id)?;
            let changed = match kind {
                8 => {
                    ui.set_name(target, text);
                    true
                }
                9 => {
                    ui.set_placeholder(target, text);
                    true
                }
                10 => {
                    ui.set_tooltip(target, text);
                    true
                }
                17 => ui.set_options(target, items()),
                _ => {
                    let width = ui.bounds(target).map_or(0., |r| r.w).max(180.);
                    ui.open_menu(target, None, width, items().map(MenuItem::new).collect())
                }
            };
            return if changed {
                Ok((true, id))
            } else {
                Err(INVALID)
            };
        }
        (11, 0) => ui.link(text),
        (12, 0) => ui.checkbox(text, false),
        (13, 0) => ui.switch(text, false),
        (14, 0) => ui.radio_group(items(), None),
        (15, 0) => ui.tab_bar(items(), 0),
        (16, 0) => ui.combo_box(items(), None),
        (20, 0) => ui.text_area(text).ok_or(INVALID)?,
        (18, 0) => ui.open_dialog(text, Layout::column(8.)),
        _ => return Err(INVALID),
    };
    Ok((true, created.raw()))
}

// SAFETY: all symbols below have unique names in the reserved v1 namespace.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn nativyra_v1_ui_number(
    handle: u64,
    kind: u32,
    min: f64,
    max: f64,
    step: f64,
    value: f64,
) -> NvResult {
    with_context(handle, |ctx| {
        if ![min, max, step, value].iter().all(|v| v.is_finite()) {
            return Err(INVALID);
        }
        let id = match kind {
            1 => ctx.ui.slider(min..=max, step, value),
            2 => ctx.ui.number_field(min..=max, step, value),
            3 if (min, max) == (0., 1.) => Some(ctx.ui.progress(known(value))),
            _ => None,
        };
        Ok((true, id.ok_or(INVALID)?.raw()))
    })
}
fn known(part: f64) -> Option<f64> {
    (part >= 0.).then_some(part)
}

fn property(ui: &Ui, id: Id, property: u32) -> Option<f64> {
    match property {
        1 => ui.check(id).map(state),
        2 => Some(ui.selected(id).map_or(-1., |i| i as f64)),
        3 => ui.value(id),
        4 => Some(ui.value(id).unwrap_or(-1.)),
        5 => ui.scroll_offset(id),
        6 => Some(ui.hidden(id).into()),
        _ => None,
    }
}
fn state(check: Check) -> f64 {
    match check {
        Check::Off => 0.,
        Check::On => 1.,
        Check::Mixed => 2.,
    }
}
#[repr(C)]
pub struct NvNumber {
    pub status: u32,
    pub value: f64,
}
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn nativyra_v1_ui_get(handle: u64, id: u64, what: u32) -> NvNumber {
    let result = with_context(handle, |ctx| {
        let id = resolve(&ctx.ui, id)?;
        let value = property(&ctx.ui, id, what).ok_or(INVALID)?;
        Ok((false, value.to_bits()))
    });
    NvNumber {
        status: result.status,
        value: f64::from_bits(result.value),
    }
}
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn nativyra_v1_ui_set(handle: u64, id: u64, what: u32, value: f64) -> NvResult {
    with_context(handle, |ctx| {
        let ui = &mut ctx.ui;
        let target = resolve(ui, id)?;
        if !value.is_finite() {
            return Err(INVALID);
        }
        let changed = match what {
            1 => {
                let check = match value {
                    0. => Check::Off,
                    1. => Check::On,
                    2. => Check::Mixed,
                    _ => return Err(INVALID),
                };
                ui.set_check(target, check)
            }
            2 if value.fract() == 0. && (-1. ..=65536.).contains(&value) => {
                ui.select(target, (value >= 0.).then_some(value as usize))
            }
            3 => ui.set_value(target, value),
            4 => ui.set_progress(target, known(value)),
            5 => ui.scroll_to(target, value),
            6 if value == 0. || value == 1. => ui.set_hidden(target, value == 1.),
            _ => return Err(INVALID),
        };
        // No change is only right when the control had the value already. A
        // number may have been brought into the range of the control.
        let now = property(ui, target, what);
        let same = match what {
            3 | 5 => now.is_some(),
            4 => now == Some(if value < 0. { -1. } else { value.min(1.) }),
            _ => now == Some(value),
        };
        if !changed && !same {
            return Err(INVALID);
        }
        Ok((changed, id))
    })
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct NvLength {
    pub unit: u32,
    pub value: f32,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct NvLayout {
    pub size: u32,
    pub display: u32,
    pub justify: u32,
    pub align: u32,
    pub align_self: u32,
    pub justify_self: u32,
    pub flags: u32,
    pub columns: u32,
    pub span: u32,
    pub gap: f32,
    pub padding: f32,
    pub grow: f32,
    pub max_width: f32,
    pub width: NvLength,
    pub height: NvLength,
}
impl NvLayout {
    fn read(self) -> Option<Layout> {
        let place = |v| {
            Some(match v {
                0 => Place::Stretch,
                1 => Place::Start,
                2 => Place::Center,
                3 => Place::End,
                _ => return None,
            })
        };
        let length = |l: NvLength| {
            Some(match l.unit {
                0 => Length::Auto,
                1 => Length::Px(l.value),
                2 => Length::Part(l.value),
                _ => return None,
            })
        };
        if self.flags > 3 || self.columns > 256 {
            return None;
        }
        let layout = Layout {
            display: match self.display {
                0 => Display::Row,
                1 => Display::Column,
                2 | 4 => Display::Grid,
                3 => Display::Stack,
                _ => return None,
            },
            columns: match self.display {
                4 => vec![GridTrack::Auto, GridTrack::Fraction(1.)],
                _ => vec![GridTrack::Fraction(1.); self.columns as usize],
            },
            justify: match self.justify {
                0 => Justify::Start,
                1 => Justify::Center,
                2 => Justify::End,
                3 => Justify::Between,
                4 => Justify::Around,
                5 => Justify::Evenly,
                _ => return None,
            },
            align: place(self.align)?,
            align_self: match self.align_self {
                0 => None,
                v => Some(place(v - 1)?),
            },
            justify_self: place(self.justify_self)?,
            scroll: self.flags & 1 != 0,
            wrap: self.flags & 2 != 0,
            span: (u16::try_from(self.span.max(1)).ok()?, 1),
            gap: (self.gap, self.gap),
            padding: Edges::all(self.padding),
            grow: self.grow,
            max_width: (self.max_width != 0.).then_some(self.max_width),
            width: length(self.width)?,
            height: length(self.height)?,
            ..Layout::default()
        };
        layout.valid().then_some(layout)
    }
}
/// # Safety
/// A non-null layout must be readable for the number of bytes in its size
/// field, which comes first.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn nativyra_v1_ui_layout(
    handle: u64,
    id: u64,
    layout: *const NvLayout,
) -> NvResult {
    with_context(handle, |ctx| {
        let target = resolve(&ctx.ui, id)?;
        let layout = if layout.is_null() {
            None
        } else {
            if !layout.is_aligned() {
                return Err(INVALID);
            }
            // SAFETY: the caller guarantees that at least the size is readable.
            let size = unsafe { (&raw const (*layout).size).read() };
            if (size as usize) < size_of::<NvLayout>() {
                return Err(INVALID);
            }
            // SAFETY: the structure is at least as large as the one known here.
            Some(unsafe { layout.read() }.read().ok_or(INVALID)?)
        };
        if !ctx.ui.set_layout(target, layout) {
            return Err(INVALID);
        }
        Ok((true, id))
    })
}
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn nativyra_v1_ui_arrange(
    handle: u64,
    width: u32,
    height: u32,
    scale: f32,
) -> NvResult {
    with_text(handle, |ctx, text| {
        let v = Viewport::new(width, height, scale).ok_or(INVALID)?;
        let text = text.get_or_insert_with(Text::default);
        Ok((ctx.ui.layout(text, v), 0))
    })
}

#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn nativyra_v1_ui_key(handle: u64, key: u32, character: u32) -> NvResult {
    with_context(handle, |ctx| {
        let key = match key {
            1 => Press::Up,
            2 => Press::Down,
            3 => Press::Left,
            4 => Press::Right,
            5 => Press::Home,
            6 => Press::End,
            7 => Press::PageUp,
            8 => Press::PageDown,
            9 => Press::Enter,
            10 => Press::Escape,
            11 => Press::Char(char::from_u32(character).ok_or(INVALID)?),
            _ => return Err(INVALID),
        };
        let response = ctx.ui.key(key);
        let used = response.is_some();
        Ok((response.is_some_and(|r| r.changed), used.into()))
    })
}
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn nativyra_v1_ui_wheel(handle: u64, pixels: f64) -> NvResult {
    with_context(handle, |ctx| {
        if !pixels.is_finite() {
            return Err(INVALID);
        }
        Ok((ctx.ui.wheel(pixels), 0))
    })
}
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn nativyra_v1_ui_tick(handle: u64) -> NvResult {
    with_context(handle, |ctx| {
        let now = Instant::now();
        let changed = ctx.ui.tick(now);
        // Rounded up, so that the wait is never too short.
        let wait = ctx.ui.deadline().map_or(u64::MAX, |at| {
            at.saturating_duration_since(now)
                .as_micros()
                .div_ceil(1000)
                .try_into()
                .unwrap_or(u64::MAX)
        });
        Ok((changed, wait))
    })
}

#[repr(C)]
#[derive(Default)]
pub struct NvUiEvent {
    pub status: u32,
    pub kind: u32,
    pub id: u64,
    pub index: u32,
    pub reserved: u32,
    pub value: f64,
}
fn describe(event: Event) -> Option<NvUiEvent> {
    let id = event.id().raw();
    let (kind, index, value) = match event {
        Event::Activated(_) => (1, 0, 0.),
        Event::Edited(_) => (2, 0, 0.),
        Event::Toggled { state: s, .. } => (3, 0, state(s)),
        Event::Selected { index, .. } => (4, index, 0.),
        Event::Changed { value, .. } => (5, 0, value),
        Event::Chosen { path, .. } => (6, *path.first()?, 0.),
        Event::Dismissed(_) => (7, 0, 0.),
        // Trees have no C interface yet.
        _ => return None,
    };
    Some(NvUiEvent {
        status: OK,
        kind,
        id,
        index: index.try_into().ok()?,
        reserved: 0,
        value,
    })
}
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn nativyra_v1_ui_event(handle: u64) -> NvUiEvent {
    let mut found = NvUiEvent::default();
    let out = std::panic::AssertUnwindSafe(&mut found);
    let result = with_context(handle, move |ctx| {
        let out = out;
        while let Some(event) = ctx.ui.next_event() {
            if let Some(event) = describe(event) {
                *out.0 = event;
                break;
            }
        }
        Ok((false, 0))
    });
    if result.status != OK {
        found = NvUiEvent {
            status: result.status,
            ..NvUiEvent::default()
        };
    }
    found
}
