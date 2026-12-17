#include "nativyra.h"
#include <assert.h>
#include <stddef.h>

int main(void) {
    const NvRect bounds = {2, 3, 90, 50};
    const NvCell cell = nativyra_v1_grid_cell(bounds, 2, 1, 2, 1);
    const NvRows visible = nativyra_v1_visible_rows(1000000, 20, 500001, 100, 2);
    assert(sizeof(NvRect) == 16 && sizeof(NvCell) == 20 && sizeof(NvRows) == 12);
    assert(offsetof(NvCell, rect) == 4 && offsetof(NvRows, end) == 8);
    assert(nativyra_v1_version() == 1);
    assert(cell.status == NV_OK && cell.rect.x == 48 && cell.rect.width == 44);
    assert(nativyra_v1_grid_cell(bounds, 2, 1, 2, UINT64_MAX).status == NV_OUT_OF_RANGE);
    assert(nativyra_v1_grid_cell(bounds, 0, 1, 2, 1).status == NV_INVALID);
    assert(visible.status == NV_OK && visible.first == 24998 && visible.end == 25008);
    return 0;
}
