#include "nativyra.h"
#include <assert.h>
#include <stddef.h>
#include <string.h>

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
    const uint8_t word[] = {'a', 0xcc, 0x81};
    uint8_t output[3] = {9, 9, 9};
    const uint64_t field = nativyra_v1_ui_text(h, 0, NV_TEXT_INPUT, word, 3).value;
    assert(nativyra_v1_ui_edit(h, field, NV_BACKSPACE, 0).status == NV_INVALID);
    assert(nativyra_v1_ui_bounds(h, field, bounds).status == NV_OK);
    assert(nativyra_v1_ui_input(h, NV_FOCUS, field, 0, 0).changed);
    assert(nativyra_v1_ui_read(h, field, NULL, 0).value == 3);
    assert(nativyra_v1_ui_read(h, field, output, 2).status == NV_CAPACITY);
    assert(output[0] == 9 && output[2] == 9);
    assert(nativyra_v1_ui_read(h, field, output, 3).status == NV_OK);
    assert(output[0] == 'a' && output[2] == 0x81);
    assert(nativyra_v1_ui_edit(h, field, NV_BACKSPACE, 0).changed);
    assert(nativyra_v1_ui_read(h, field, NULL, 0).value == 0);
    assert(sizeof(NvLayout) == 68 && offsetof(NvLayout, width) == 52);
    assert(sizeof(NvUiEvent) == 32 && offsetof(NvUiEvent, value) == 24);
    assert(sizeof(NvNumber) == 16);
    const uint64_t box = nativyra_v1_ui_text(h, 0, NV_CHECKBOX, (const uint8_t *)"On", 2).value;
    NvLayout layout;
    memset(&layout, 0, sizeof layout);
    assert(nativyra_v1_ui_layout(h, box, &layout).status == NV_INVALID);
    layout.size = sizeof layout;
    assert(nativyra_v1_ui_layout(h, box, &layout).status == NV_OK);
    layout.display = 99;
    assert(nativyra_v1_ui_layout(h, box, &layout).status == NV_INVALID);
    assert(nativyra_v1_ui_arrange(h, 100, 60, 1).changed);
    /* The backspace above. */
    assert(nativyra_v1_ui_event(h).kind == NV_EDITED);
    assert(nativyra_v1_ui_event(h).kind == NV_NO_EVENT);
    assert(nativyra_v1_ui_input(h, NV_CLICK, box, 0, 0).status == NV_OK);
    const NvUiEvent event = nativyra_v1_ui_event(h);
    assert(event.kind == NV_TOGGLED && event.id == box && event.value == 1);
    assert(nativyra_v1_ui_get(h, box, NV_CHECKED).value == 1);
    assert(nativyra_v1_ui_get(h, box, 99).status == NV_INVALID);
    assert(nativyra_v1_ui_layout(h, box, NULL).status == NV_OK);
    assert(nativyra_v1_ui_key(h, NV_KEY_CHARACTER, 0xd800).status == NV_INVALID);
    assert(nativyra_v1_ui_destroy(h).status == NV_OK);
    assert(nativyra_v1_ui_event(h).status == NV_STALE);
    assert(nativyra_v1_ui_destroy(h).status == NV_STALE);
    return 0;
}
