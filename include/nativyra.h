#ifndef NATIVYRA_H
#define NATIVYRA_H
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

#define NV_OK 0u
#define NV_INVALID 1u
#define NV_OUT_OF_RANGE 2u
#define NV_INTERNAL 3u

typedef struct { float x, y, width, height; } NvRect;
typedef struct { uint32_t status; NvRect rect; } NvCell;
typedef struct { uint32_t status, first, end; } NvRows;

uint32_t nativyra_v1_version(void);
NvCell nativyra_v1_grid_cell(NvRect bounds, uint32_t columns, uint32_t rows,
                             float gap, uint64_t index);
NvRows nativyra_v1_visible_rows(uint32_t count, double height, double offset,
                               double viewport, uint32_t overscan);

/* UI contexts and all their controls belong to the creating thread. */
#define NV_STALE 4u
#define NV_THREAD 5u
#define NV_CAPACITY 6u
typedef struct { uint32_t status, changed; uint64_t value; } NvResult;
enum NvKind { NV_SET_TEXT, NV_LABEL, NV_BUTTON, NV_GROUP,
              NV_TEXT_INPUT, NV_INSERT, NV_PREEDIT, NV_PASTE };
enum NvEdit { NV_LEFT = 1, NV_RIGHT, NV_HOME, NV_END, NV_BACKSPACE, NV_DELETE,
              NV_SELECT_ALL, NV_CANCEL_PREEDIT, NV_WORD_LEFT, NV_WORD_RIGHT,
              NV_BACKSPACE_WORD, NV_DELETE_WORD, NV_UNDO, NV_REDO };
/* The last three apply to text fields. The limit is in bytes, 512 for a new
   field and at most 4096. */
enum NvControlOp { NV_REMOVE = 1, NV_ENABLE, NV_PARENT, NV_MAX_LENGTH,
                   NV_MASKED, NV_READ_ONLY };
enum NvEvent { NV_MOVE = 1, NV_DOWN, NV_UP, NV_CANCEL, NV_TAB, NV_BACKTAB,
               NV_ACTIVATE, NV_FOCUS, NV_CLICK, NV_LEAVE };

NvResult nativyra_v1_ui_create(void);
NvResult nativyra_v1_ui_destroy(uint64_t ui);
/* Create with id zero or use NV_SET_TEXT on an existing id. UTF-8, max 4096
   bytes. Supply len readable bytes until return. NULL allowed for len zero.
   NV_INSERT rejects text that does not fit or has control characters.
   NV_PASTE turns line breaks and tabs into spaces, keeps what fits and
   returns the number of bytes left out. */
NvResult nativyra_v1_ui_text(uint64_t ui, uint64_t id, uint32_t kind,
                             const uint8_t *data, uint32_t len);
/* Read committed UTF-8, no terminator. NULL and zero query the byte count.
   Otherwise supply exclusive writable storage. No partial writes. */
NvResult nativyra_v1_ui_read(uint64_t ui, uint64_t id, uint8_t *data, uint32_t capacity);
NvResult nativyra_v1_ui_edit(uint64_t ui, uint64_t id, uint32_t op, uint32_t extend);
NvResult nativyra_v1_ui_bounds(uint64_t ui, uint64_t id, NvRect bounds);
NvResult nativyra_v1_ui_control(uint64_t ui, uint64_t id, uint32_t op, uint64_t arg);
NvResult nativyra_v1_ui_input(uint64_t ui, uint32_t event, uint64_t target,
                              float x, float y);
/* Exclusive writable aligned array of capacity uint32_t elements. */
NvResult nativyra_v1_ui_paint(uint64_t ui, uint32_t width, uint32_t height,
                              float scale, uint32_t *pixels, uint64_t capacity);

#ifdef __cplusplus
}
#endif
#endif
