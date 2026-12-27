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
              NV_TEXT_INPUT, NV_INSERT, NV_PREEDIT, NV_PASTE,
              /* Existing id: name for assistive technology, hint in an empty
                 field, tooltip. */
              NV_NAME, NV_PLACEHOLDER, NV_TOOLTIP,
              /* Id zero creates these. */
              NV_LINK, NV_CHECKBOX, NV_SWITCH,
              /* One item per line, separated by \n. NV_OPTIONS replaces those
                 of an existing combo box. */
              NV_RADIO, NV_TABS, NV_COMBO, NV_OPTIONS,
              /* Creates an open dialog with this name and returns the group
                 for its content, a column unless given another layout. */
              NV_DIALOG,
              /* Opens a menu at an existing control, one item per line. */
              NV_MENU,
              /* Text field with several lines and up to 1 MiB, which also
                 applies to later calls with its id. */
              NV_TEXT_AREA };
enum NvEdit { NV_LEFT = 1, NV_RIGHT, NV_HOME, NV_END, NV_BACKSPACE, NV_DELETE,
              NV_SELECT_ALL, NV_CANCEL_PREEDIT, NV_WORD_LEFT, NV_WORD_RIGHT,
              NV_BACKSPACE_WORD, NV_DELETE_WORD, NV_UNDO, NV_REDO,
              /* Home and End go to the ends of a line in a text area. */
              NV_LINE_UP, NV_LINE_DOWN, NV_PAGE_UP, NV_PAGE_DOWN,
              NV_TEXT_START, NV_TEXT_END };
/* The last three apply to text fields. The limit is in bytes, 512 for a new
   field and at most 4096. */
enum NvControlOp { NV_REMOVE = 1, NV_ENABLE, NV_PARENT, NV_MAX_LENGTH,
                   NV_MASKED, NV_READ_ONLY,
                   /* Both take a dialog. NV_DEFAULT needs the button that
                      Enter activates as argument, the other zero. */
                   NV_DEFAULT, NV_CLOSE_DIALOG };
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

/* Sliders and number fields. Both also need a name. NV_PROGRESS has a range
   from 0 to 1, ignores the step, and a negative value means unknown. */
enum NvNumberKind { NV_SLIDER = 1, NV_NUMBER, NV_PROGRESS };
NvResult nativyra_v1_ui_number(uint64_t ui, uint32_t kind, double min, double max,
                               double step, double value);

/* NV_CHECKED: 0, 1 or 2 for mixed, which check boxes accept.
   NV_SELECTED: index in a radio group, tab bar or combo box, -1 for none.
   NV_VALUE: slider or number field, brought into its range.
   NV_PART: progress from 0 to 1, negative for unknown.
   NV_SCROLL: distance from the top of a scroll area.
   NV_HIDDEN: 0 or 1, needs a layout. */
enum NvProperty { NV_CHECKED = 1, NV_SELECTED, NV_VALUE, NV_PART, NV_SCROLL, NV_HIDDEN };
typedef struct { uint32_t status; double value; } NvNumber;
NvNumber nativyra_v1_ui_get(uint64_t ui, uint64_t id, uint32_t property);
NvResult nativyra_v1_ui_set(uint64_t ui, uint64_t id, uint32_t property, double value);

/* A form is a grid with a column as wide as the captions and one for the rest. */
enum NvDisplay { NV_ROW, NV_COLUMN, NV_GRID, NV_STACK, NV_FORM };
enum NvJustify { NV_JUSTIFY_START, NV_JUSTIFY_CENTER, NV_JUSTIFY_END,
                 NV_JUSTIFY_BETWEEN, NV_JUSTIFY_AROUND, NV_JUSTIFY_EVENLY };
enum NvPlace { NV_STRETCH, NV_START, NV_CENTER, NV_FINISH };
enum NvLayoutFlag { NV_SCROLLS = 1, NV_WRAPS = 2 };
enum NvUnit { NV_AUTO, NV_PX, NV_FRACTION_OF_PARENT };
typedef struct { uint32_t unit; float value; } NvLength;
/* Set all to zero and size to sizeof(NvLayout), then change what differs. */
typedef struct {
  uint32_t size;
  uint32_t display, justify, align;
  uint32_t align_self;   /* 0 as the parent says, otherwise NvPlace + 1 */
  uint32_t justify_self; /* place in a grid cell or stack */
  uint32_t flags;
  uint32_t columns;      /* equal columns of a grid, 0 for one as wide as needed */
  uint32_t span;         /* columns that a grid child covers, 0 like 1 */
  float gap, padding;
  float grow;            /* share of the free space of the parent */
  float max_width;       /* 0 for none */
  NvLength width, height;
} NvLayout;
/* Let the parent arrange a control. NULL leaves it to
   nativyra_v1_ui_bounds again. */
NvResult nativyra_v1_ui_layout(uint64_t ui, uint64_t id, const NvLayout *layout);
/* Apply layouts for a window of this physical size before input. Painting
   does the same. changed says whether anything moved. */
NvResult nativyra_v1_ui_arrange(uint64_t ui, uint32_t width, uint32_t height, float scale);

/* Keys that no text field used. value is 0 when the UI had no use for the key.
   Then Enter may be sent as NV_ACTIVATE. character is a Unicode code point and
   only read for NV_KEY_CHARACTER. */
enum NvKey { NV_KEY_UP = 1, NV_KEY_DOWN, NV_KEY_LEFT, NV_KEY_RIGHT, NV_KEY_HOME,
             NV_KEY_END, NV_KEY_PAGE_UP, NV_KEY_PAGE_DOWN, NV_KEY_ENTER,
             NV_KEY_ESCAPE, NV_KEY_CHARACTER };
NvResult nativyra_v1_ui_key(uint64_t ui, uint32_t key, uint32_t character);
/* Logical pixels at the pointer, positive towards later content. Not changed
   when nothing there could move. */
NvResult nativyra_v1_ui_wheel(uint64_t ui, double pixels);
/* Tooltips and submenus need time. Call it after input and again after value
   milliseconds, UINT64_MAX for no need. changed asks for a new frame. */
NvResult nativyra_v1_ui_tick(uint64_t ui);

/* Changes made by the user, oldest first, kind 0 when there are no more. At
   most 1024 are kept. NV_ACTIVATED and the result of nativyra_v1_ui_input
   report the same activation. */
enum NvUiEventKind { NV_NO_EVENT, NV_ACTIVATED, NV_EDITED, NV_TOGGLED, NV_CHOSE_ITEM,
                     NV_CHANGED, NV_CHOSE_MENU, NV_DISMISSED };
typedef struct {
  uint32_t status, kind;
  uint64_t id;
  uint32_t index;    /* NV_CHOSE_ITEM and NV_CHOSE_MENU */
  uint32_t reserved;
  double value;      /* NV_TOGGLED: like NV_CHECKED. NV_CHANGED: new value */
} NvUiEvent;
NvUiEvent nativyra_v1_ui_event(uint64_t ui);

#ifdef __cplusplus
}
#endif
#endif
