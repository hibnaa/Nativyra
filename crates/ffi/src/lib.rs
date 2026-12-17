//! Preview C ABI for stateless layout. The only unsafe attributes assign
//! reserved, versioned symbols. No caller-provided memory is dereferenced.
use nativyra_core::Rect;
use nativyra_layout::{Grid, visible_rows};
use std::panic::catch_unwind;

const OK: u32 = 0;
const INVALID: u32 = 1;
const OUT_OF_RANGE: u32 = 2;
const INTERNAL: u32 = 3;

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct NvRect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}
#[repr(C)]
pub struct NvCell {
    pub status: u32,
    pub rect: NvRect,
}
#[repr(C)]
pub struct NvRows {
    pub status: u32,
    pub first: u32,
    pub end: u32,
}

// SAFETY: the nativyra_v1_ namespace has one definition of each export.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn nativyra_v1_version() -> u32 {
    1
}

// SAFETY: unique export. Only fixed-width by-value inputs and outputs.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn nativyra_v1_grid_cell(
    bounds: NvRect,
    columns: u32,
    rows: u32,
    gap: f32,
    index: u64,
) -> NvCell {
    let error = |status| NvCell {
        status,
        rect: NvRect::default(),
    };
    catch_unwind(|| {
        let rect = Rect::new(bounds.x, bounds.y, bounds.width, bounds.height);
        let Some(grid) = Grid::new(rect, columns, rows, gap) else {
            return error(INVALID);
        };
        let Some(r) = grid.cell(index) else {
            return error(OUT_OF_RANGE);
        };
        if !r.valid() {
            return error(INVALID);
        }
        NvCell {
            status: OK,
            rect: NvRect {
                x: r.x,
                y: r.y,
                width: r.w,
                height: r.h,
            },
        }
    })
    .unwrap_or_else(|_| error(INTERNAL))
}

// SAFETY: unique export. The supported targets have at least 32-bit usize.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn nativyra_v1_visible_rows(
    count: u32,
    height: f64,
    offset: f64,
    viewport: f64,
    overscan: u32,
) -> NvRows {
    let error = |status| NvRows {
        status,
        first: 0,
        end: 0,
    };
    catch_unwind(|| {
        if !height.is_finite()
            || height <= 0.
            || !offset.is_finite()
            || !viewport.is_finite()
            || viewport < 0.
        {
            return error(INVALID);
        }
        let range = visible_rows(count as usize, height, offset, viewport, overscan as usize);
        NvRows {
            status: OK,
            first: range.start as u32,
            end: range.end as u32,
        }
    })
    .unwrap_or_else(|_| error(INTERNAL))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sizes_and_errors() {
        assert_eq!(size_of::<NvRect>(), 16);
        assert_eq!(size_of::<NvCell>(), 20);
        assert_eq!(size_of::<NvRows>(), 12);
        assert_eq!(
            nativyra_v1_visible_rows(u32::MAX, 1., 1., 1., u32::MAX).end,
            u32::MAX
        );
        assert_eq!(
            nativyra_v1_visible_rows(1, 1., f64::NAN, 1., 0).status,
            INVALID
        );
        assert_eq!(
            nativyra_v1_grid_cell(NvRect::default(), 1, 1, 0., 0).status,
            INVALID
        );
    }
}
