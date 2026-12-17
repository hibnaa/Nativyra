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
    assert(sizeof(NvResult) == 16 && offsetof(NvResult, value) == 8);
    const NvResult ui = nativyra_v1_ui_create();
    assert(ui.status == NV_OK && ui.value != 0);
    const uint64_t h = ui.value;
    const uint8_t invalid[] = {0xff};
    assert(nativyra_v1_ui_text(h, 0, NV_LABEL, invalid, 1).status == NV_INVALID);
    assert(nativyra_v1_ui_text(h, 0, NV_LABEL, NULL, 1).status == NV_INVALID);
    const NvResult button = nativyra_v1_ui_text(h, 0, NV_BUTTON, (const uint8_t *)"Go", 2);
    assert(button.status == NV_OK);
    assert(nativyra_v1_ui_bounds(h, button.value, bounds).status == NV_OK);
    assert(nativyra_v1_ui_input(h, NV_MOVE, 0, 12, 12).changed);
    assert(nativyra_v1_ui_input(h, NV_DOWN, 0, 0, 0).changed);
    uint32_t pixels[100 * 60] = {0};
    assert(nativyra_v1_ui_paint(h, 100, 60, 1, pixels, 5999).status == NV_CAPACITY);
    assert(pixels[0] == 0);
    assert(nativyra_v1_ui_paint(h, 100, 60, 1, pixels, 6000).status == NV_OK);
    assert(pixels[0] != pixels[3020]);
    assert(nativyra_v1_ui_control(h, button.value, NV_REMOVE, 0).status == NV_OK);
    assert(nativyra_v1_ui_input(h, NV_UP, 0, 0, 0).value == 0);
    assert(nativyra_v1_ui_input(h, NV_CLICK, button.value, 0, 0).status == NV_STALE);
    assert(nativyra_v1_ui_destroy(h).status == NV_OK);
    assert(nativyra_v1_ui_destroy(h).status == NV_STALE);
    return 0;
}
