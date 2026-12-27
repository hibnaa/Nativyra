//! Synchronous host-driven UI. No foreign pointers survive a call.
use super::{INTERNAL, INVALID, NvRect, OK};
use nativyra_core::{Rect, Viewport};
use nativyra_render::Text;
use nativyra_ui::{Align, Edit, Id, Input, Style, Ui};
use std::{
    cell::RefCell,
    collections::HashMap,
    panic::{UnwindSafe, catch_unwind},
    sync::atomic::{AtomicU32, Ordering},
};

const STALE: u32 = 4;
const THREAD: u32 = 5;
const CAPACITY: u32 = 6;
/// Part of the v1 contract. Fields hold more after NV_MAX_LENGTH.
const FIELD_BYTES: usize = 512;
/// Most that a text area holds.
const AREA_BYTES: u32 = 1024 * 1024;

#[repr(C)]
pub struct NvResult {
    pub status: u32,
    pub changed: u32,
    pub value: u64,
}

pub(super) type Outcome = Result<(bool, u64), u32>;
fn guard(f: impl FnOnce() -> Outcome + UnwindSafe) -> NvResult {
    match catch_unwind(f).unwrap_or(Err(INTERNAL)) {
        Ok((changed, value)) => NvResult {
            status: OK,
            changed: changed.into(),
            value,
        },
        Err(status) => NvResult {
            status,
            changed: 0,
            value: 0,
        },
    }
}

#[derive(Default)]
pub(super) struct Context {
    pub(super) ui: Ui,
    /// A panic left this context half updated. Only destroy accepts it.
    broken: bool,
}
struct Registry {
    owner: u32,
    next: u32,
    contexts: HashMap<u64, Context>,
    /// Font data and glyph caches shared by all contexts of this thread.
    text: Option<Text>,
}
thread_local! {
    static REGISTRY: RefCell<Registry> = {
        static NEXT:AtomicU32=AtomicU32::new(1);
        let owner=NEXT.try_update(Ordering::Relaxed,Ordering::Relaxed,|v|v.checked_add(1)).expect("thread identities exhausted");
        RefCell::new(Registry{owner,next:0,contexts:HashMap::new(),text:None})
    };
}
fn registry(handle: u64, f: impl FnOnce(&mut Registry) -> Outcome) -> Outcome {
    REGISTRY.with(|cell| {
        let mut r = cell.try_borrow_mut().map_err(|_| INTERNAL)?;
        if handle != 0 && handle >> 32 != u64::from(r.owner) {
            return Err(THREAD);
        }
        f(&mut r)
    })
}
pub(super) fn with_context(
    handle: u64,
    f: impl FnOnce(&mut Context) -> Outcome + UnwindSafe,
) -> NvResult {
    with_text(handle, |ctx, _| f(ctx))
}
pub(super) fn with_text(
    handle: u64,
    f: impl FnOnce(&mut Context, &mut Option<Text>) -> Outcome + UnwindSafe,
) -> NvResult {
    let mut finished = false;
    let done = std::panic::AssertUnwindSafe(&mut finished);
    let result = guard(move || {
        let done = done;
        let outcome = registry(handle, |r| {
            let ctx = r.contexts.get_mut(&handle).ok_or(STALE)?;
            if ctx.broken {
                return Err(INTERNAL);
            }
            f(ctx, &mut r.text)
        });
        *done.0 = true;
        outcome
    });
    if !finished {
        // The shared text state may be half updated as well. It is only a
        // cache, so other contexts continue with a new one.
        let _ = registry(handle, |r| {
            r.text = None;
            if let Some(ctx) = r.contexts.get_mut(&handle) {
                ctx.broken = true;
            }
            Ok((false, 0))
        });
    }
    result
}
pub(super) fn resolve(ui: &Ui, id: u64) -> Result<Id, u32> {
    ui.resolve(id).ok_or(STALE)
}

// SAFETY: all symbols below have unique names in the reserved v1 namespace.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn nativyra_v1_ui_create() -> NvResult {
    guard(|| {
        registry(0, |r| {
            r.next = r.next.checked_add(1).ok_or(INTERNAL)?;
            let handle = (u64::from(r.owner) << 32) | u64::from(r.next);
            r.contexts.insert(handle, Context::default());
            Ok((false, handle))
        })
    })
}
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn nativyra_v1_ui_destroy(handle: u64) -> NvResult {
    guard(|| {
        registry(handle, |r| {
            r.contexts.remove(&handle).ok_or(STALE)?;
            Ok((false, 0))
        })
    })
}

/// # Safety
/// For nonzero len, data must be readable for len bytes for the duration of this call.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn nativyra_v1_ui_text(
    handle: u64,
    id: u64,
    kind: u32,
    data: *const u8,
    len: u32,
) -> NvResult {
    with_context(handle, |ctx| {
        // Only text areas take more, which also bounds the slice below.
        let area = kind == 20 || ctx.ui.resolve(id).is_some_and(|id| ctx.ui.is_text_area(id));
        let limit = if area { AREA_BYTES } else { 4096 };
        if len > limit || (len != 0 && data.is_null()) {
            return Err(INVALID);
        }
        let bytes = if len == 0 {
            &[][..]
        } else {
            // SAFETY: the caller guarantees immutable input. Length is bounded above.
            unsafe { std::slice::from_raw_parts(data, len as usize) }
        };
        let text = std::str::from_utf8(bytes).map_err(|_| INVALID)?;
        // Pasted text is cleaned instead, see below.
        if kind != 7 && text.contains(['\r', '\0']) || kind < 7 && !area && text.contains('\n') {
            return Err(INVALID);
        }
        let ui = &mut ctx.ui;
        if kind > 7 {
            return super::widgets::text(ui, kind, id, text);
        }
        let control = match (kind, id) {
            (0, _) => {
                let target = resolve(ui, id)?;
                let changed = ui.set_text(target, text);
                if !changed && ui.text(target) != Some(text) {
                    return Err(INVALID);
                }
                return Ok((changed, id));
            }
            (1, 0) => ui.label(text, 18., Align::Start),
            (2, 0) => ui.button(text, Style::Normal),
            (3, 0) if text.is_empty() => ui.group(Rect::default()),
            (4, 0) if text.len() <= FIELD_BYTES => {
                let field = ui.text_input(text).ok_or(INVALID)?;
                ui.set_max_len(field, FIELD_BYTES);
                field
            }
            (7, _) => {
                let target = resolve(ui, id)?;
                if ui.editing() != Some(target) {
                    return Err(INVALID);
                }
                let changed = ui.edit(Edit::Insert(text), false);
                return Ok((changed, ui.truncated(target) as u64));
            }
            (5 | 6, _) => {
                let target = resolve(ui, id)?;
                if ui.editing() != Some(target) || !ui.accepts_insertion(text) {
                    return Err(INVALID);
                }
                let edit = if kind == 5 {
                    Edit::Insert(text)
                } else {
                    Edit::Preedit(text, None)
                };
                return Ok((ui.edit(edit, false), id));
            }
            _ => return Err(INVALID),
        };
        Ok((true, control.raw()))
    })
}

/// Read committed UTF-8 without a terminator. Use a null buffer and zero
/// capacity to query the exact size. Never copy a partial code point.
///
/// # Safety
/// A non-null destination must be exclusively writable for capacity bytes.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn nativyra_v1_ui_read(
    handle: u64,
    id: u64,
    data: *mut u8,
    capacity: u32,
) -> NvResult {
    with_context(handle, |ctx| {
        let target = resolve(&ctx.ui, id)?;
        let bytes = ctx.ui.text(target).ok_or(STALE)?.as_bytes();
        if data.is_null() {
            if capacity != 0 {
                return Err(INVALID);
            }
        } else {
            if bytes.len() > capacity as usize {
                return Err(CAPACITY);
            }
            // SAFETY: the caller supplied a non-overlapping writable buffer.
            unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), data, bytes.len()) };
        }
        Ok((false, bytes.len() as u64))
    })
}

#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn nativyra_v1_ui_edit(handle: u64, id: u64, op: u32, extend: u32) -> NvResult {
    with_context(handle, |ctx| {
        let target = resolve(&ctx.ui, id)?;
        if extend > 1 || ctx.ui.editing() != Some(target) {
            return Err(INVALID);
        }
        let edit = match op {
            1 => Edit::Left,
            2 => Edit::Right,
            3 => Edit::Home,
            4 => Edit::End,
            5 => Edit::Backspace,
            6 => Edit::Delete,
            7 => Edit::SelectAll,
            8 => Edit::Cancel,
            9 => Edit::WordLeft,
            10 => Edit::WordRight,
            11 => Edit::BackspaceWord,
            12 => Edit::DeleteWord,
            13 => Edit::Undo,
            14 => Edit::Redo,
            15 => Edit::Up,
            16 => Edit::Down,
            17 => Edit::PageUp,
            18 => Edit::PageDown,
            19 => Edit::TextStart,
            20 => Edit::TextEnd,
            _ => return Err(INVALID),
        };
        Ok((ctx.ui.edit(edit, extend != 0), id))
    })
}
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn nativyra_v1_ui_bounds(handle: u64, id: u64, bounds: NvRect) -> NvResult {
    with_context(handle, |ctx| {
        let id = resolve(&ctx.ui, id)?;
        let r = Rect::new(bounds.x, bounds.y, bounds.width, bounds.height);
        if !r.valid() {
            return Err(INVALID);
        }
        ctx.ui.set_bounds(id, r);
        Ok((true, 0))
    })
}
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn nativyra_v1_ui_control(handle: u64, id: u64, op: u32, arg: u64) -> NvResult {
    with_context(handle, |ctx| {
        let ui = &mut ctx.ui;
        let id = resolve(ui, id)?;
        match op {
            1 if arg == 0 => {
                ui.remove(id);
            }
            2 if arg <= 1 => ui.set_enabled(id, arg == 1),
            3 => {
                let parent = if arg == 0 {
                    None
                } else {
                    Some(resolve(ui, arg)?)
                };
                if !ui.set_parent(id, parent) {
                    return Err(INVALID);
                }
            }
            4 => {
                let bytes = usize::try_from(arg).map_err(|_| INVALID)?;
                if !ui.set_max_len(id, bytes) {
                    return Err(INVALID);
                }
            }
            5 if arg <= 1 => ui.set_masked(id, arg == 1),
            6 if arg <= 1 => ui.set_read_only(id, arg == 1),
            7 => {
                let button = resolve(ui, arg)?;
                if !ui.set_default(id, button) {
                    return Err(INVALID);
                }
            }
            8 if arg == 0 => {
                if !ui.close_dialog(id) {
                    return Err(INVALID);
                }
            }
            _ => return Err(INVALID),
        }
        Ok((true, 0))
    })
}
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn nativyra_v1_ui_input(
    handle: u64,
    event: u32,
    target: u64,
    x: f32,
    y: f32,
) -> NvResult {
    with_context(handle, |ctx| {
        let ui = &mut ctx.ui;
        let input = match event {
            1 if x.is_finite() && y.is_finite() => Input::Move(x, y),
            2 => Input::Down,
            3 => Input::Up,
            4 => Input::Cancel,
            5 | 6 => Input::Tab {
                reverse: event == 6,
            },
            7 => Input::Activate,
            8 => Input::Focus(resolve(ui, target)?),
            9 => Input::Click(resolve(ui, target)?),
            10 => Input::Leave,
            _ => return Err(INVALID),
        };
        let response = ui.input(input);
        Ok((response.changed, response.activated.map_or(0, Id::raw)))
    })
}

/// # Safety
/// pixels must be aligned and exclusively writable for width * height u32s
/// when capacity is sufficient. No output is written on error.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn nativyra_v1_ui_paint(
    handle: u64,
    width: u32,
    height: u32,
    scale: f32,
    pixels: *mut u32,
    capacity: u64,
) -> NvResult {
    with_text(handle, |ctx, text| {
        let v = Viewport::new(width, height, scale).ok_or(INVALID)?;
        let len = u64::from(width) * u64::from(height);
        if len > 16_777_216 || pixels.is_null() || !pixels.is_aligned() {
            return Err(INVALID);
        }
        if len > capacity {
            return Err(CAPACITY);
        }
        let text = text.get_or_insert_with(Text::default);
        ctx.ui.layout(text, v);
        let scene = ctx.ui.scene(v, text);
        let mut frame = vec![0; len as usize];
        scene
            .paint(&mut frame, scene.bounds())
            .map_err(|_| INTERNAL)?;
        // SAFETY: destination is caller-owned and disjoint from our new allocation.
        unsafe { std::ptr::copy_nonoverlapping(frame.as_ptr(), pixels, len as usize) };
        Ok((false, len))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn panic_breaks_only_its_own_context() {
        let bad = nativyra_v1_ui_create().value;
        let good = nativyra_v1_ui_create().value;
        assert_eq!(with_context(bad, |_| panic!("test")).status, INTERNAL);
        assert_eq!(nativyra_v1_ui_input(bad, 4, 0, 0., 0.).status, INTERNAL);
        assert_eq!(nativyra_v1_ui_input(good, 4, 0, 0., 0.).status, OK);
        assert_eq!(nativyra_v1_ui_destroy(bad).status, OK);
        assert_eq!(nativyra_v1_ui_destroy(good).status, OK);
    }
    #[test]
    fn contexts_of_a_thread_share_fonts() {
        let paint = |h| {
            let mut px = [0u32; 64];
            // SAFETY: the array holds the 8 by 8 pixels passed as capacity.
            #[allow(unsafe_code)]
            let r = unsafe { nativyra_v1_ui_paint(h, 8, 8, 1., px.as_mut_ptr(), 64) };
            r.status
        };
        let (a, b) = (nativyra_v1_ui_create().value, nativyra_v1_ui_create().value);
        assert_eq!((paint(a), paint(b)), (OK, OK));
        REGISTRY.with(|r| assert!(r.borrow().text.is_some()));
        assert_eq!(nativyra_v1_ui_destroy(a).status, OK);
        assert_eq!(paint(b), OK);
        assert_eq!(nativyra_v1_ui_destroy(b).status, OK);
    }
    #[test]
    fn context_thread_and_teardown() {
        let h = nativyra_v1_ui_create().value;
        assert_ne!(h, 0);
        assert_eq!(
            std::thread::spawn(move || nativyra_v1_ui_destroy(h).status)
                .join()
                .unwrap(),
            THREAD
        );
        assert_eq!(nativyra_v1_ui_destroy(h).status, OK);
        assert_eq!(nativyra_v1_ui_destroy(h).status, STALE);
    }
}
