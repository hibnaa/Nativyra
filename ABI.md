# Native ABI preview

Build with `cargo build --locked -p nativyra-ffi`. The library in target/debug is nativyra_ffi.dll, libnativyra_ffi.so or libnativyra_ffi.dylib. See [the public header](include/nativyra.h), [the C and C++ test](tests/abi.c) and [Python wrapper](bindings/python/nativyra.py).

The C calling convention uses fixed-width integers, 32-bit float coordinates, 64-bit double scroll inputs and C-layout structs returned by value. Layout calls are stateless and usable on any thread. There are no retained pointers, callbacks or ownership transfers. Layout errors return zeroed payloads. Unwinding panics in layout are caught. Process aborts cannot be caught.

- **nativyra_v1_version** returns 1. This is a preview namespace. Stable compatibility has not been declared. Incompatible released changes will require a new namespace.
- **nativyra_v1_grid_cell** takes logical bounds, column and row counts, a nonnegative gap and a zero-based row-major index. It returns a status and cell bounds.
- **nativyra_v1_visible_rows** takes row count, positive fixed row height, vertical offset, viewport height and symmetric overscan in rows. It returns a half-open range. Negative offsets clamp to zero. Zero viewport returns an empty range.
- Status codes are NV_OK (0), NV_INVALID (1), NV_OUT_OF_RANGE (2) and NV_INTERNAL (3). NvRect, NvCell and NvRows occupy 16, 20 and 12 bytes respectively on the tested Windows x64 ABI.

## Python 3.10+

From the repository root after building the native library on Windows, run the following code. Adjust the file name for your OS. Load only a trusted local library.

```python
from bindings.python.nativyra import Layout, Rect

layout = Layout("target/debug/nativyra_ffi.dll")
print(layout.cell(Rect(2, 3, 90, 50), 2, 1, 1, gap=2))
print(layout.visible_rows(1_000_000, 20, 500_001, 100, overscan=2))
```

Run `python -B bindings/python/test_layout.py` for an end-to-end check. The wrapper maps invalid arguments to ValueError and out-of-bounds cells to IndexError.

## C and C++

On Windows x64 with MinGW GCC, run `gcc -std=c11 -Iinclude tests/abi.c target/debug/nativyra_ffi.dll -o target/debug/abi.exe` then execute target/debug/abi.exe. Use g++ with -std=c++17 for the same header from C++. On Linux use `cc -Iinclude tests/abi.c -Ltarget/debug -lnativyra_ffi -o target/debug/abi` and `LD_LIBRARY_PATH=target/debug target/debug/abi`.

## Synchronous UI preview

Use nativyra_v1_ui_create and destroy on the same thread. Keep the library loaded for the entire lifetime. Both contexts and controls have opaque 64-bit IDs. All UI calls return a 16-byte NvResult. Check status first. NV_STALE (4) covers removed or foreign controls and closed contexts. NV_THREAD (5) signals the wrong owner thread. NV_CAPACITY (6) signals short output. Destroy the context after an internal error.

- ui_text creates a label, button or group and returns its ID in value. Use id zero and an empty string for groups. NV_SET_TEXT updates an existing control. Supply up to 4096 UTF-8 bytes without NUL or line breaks, except where a kind takes one item per line. Input must stay readable and immutable during the call.
- ui_bounds uses logical pixels. ui_control removes a subtree with argument zero, sets enabled with 0 or 1, or assigns a parent group with zero for the root.
- ui_input uses logical coordinates for NV_MOVE. Pass a target for NV_FOCUS and NV_CLICK. Other events use current interaction state. Value is the activated control or zero. Redraw on changed or activation. Bounds and control operations conservatively report changed on success.
- ui_paint writes a complete physical frame in row-major 0x00RRGGBB. Capacity and return value are pixel counts. Supply exclusive aligned uint32_t storage for the whole call. The frame limit is 16,777,216 pixels. The native side copies from temporary storage and retains no foreign pointer.

```python
from bindings.python.nativyra import Event, Rect, Ui

with Ui("target/debug/nativyra_ffi.dll") as ui:
    button = ui.button("Go")
    ui.bounds(button, Rect(1, 1, 96, 34))
    assert ui.input(Event.CLICK, button).activated == button
    pixels = ui.paint(120, 50)
```

The caller drives input and presentation. Native windows, GPU, semantics, signals, trees, nested menus and list bindings remain open.

## C++17 scoped UI

Include nativyra.hpp and link the same native library. Keep the noncopyable Ui object on the creating thread. Its destructor releases the context. Exceptions expose the native status through nativyra::Error. Text arguments use UTF-8 string views, copied during each call.

```cpp
nativyra::Ui ui;
auto run = ui.button("Run");
ui.bounds(run, {5, 5, 110, 50});
if (ui.input(NV_CLICK, run).activated == run) ui.set_text(run, "Done");
auto pixels = ui.paint(120, 60);
```

Build the debug native library, then run `cmake -S tests -B target/clients`, `cmake --build target/clients --config Debug` and `ctest --test-dir target/clients -C Debug --output-on-failure`. Use a developer shell and -G Ninja on Windows if CMake lacks a generator for the installed Visual Studio version.

## .NET 10

Reference bindings/dotnet/Nativyra.csproj and place the native library for the process architecture next to Nativyra.dll. The source-generated imports cover layout, the UI context, strings, bounds, parenting, activation and CPU rendering to a caller-owned Span. Use a synchronous using scope on the creating thread. Dispose before leaving that thread. There is no finalizer because destruction on another thread would fail.

```csharp
using Nativyra;

using var ui = new Ui();
var button = ui.Button("Run");
ui.SetBounds(button, new Rect(0, 0, 120, 60));
if (ui.Send(Input.Click, button).Activated == button) ui.SetText(button, "Done");
var frame = new uint[120 * 60];
ui.Paint(120, 60, frame);
```

After the debug Cargo build run `dotnet run --project tests/dotnet -c Release`. To use a release native library, build nativyra-ffi with --release and add `-p:NativeDir=../../target/release` to that dotnet command.

## Single-line editing

Create an NV_TEXT_INPUT with ui_text, assign bounds and send NV_FOCUS. A new field holds 512 UTF-8 bytes without control characters or line separators. NV_MAX_LENGTH changes that up to 4096. NV_PREEDIT replaces the composition preview with the caret at its end. NV_INSERT commits the supplied string over the current selection and rejects what does not fit. NV_PASTE is meant for clipboard text: it turns line breaks and tabs into spaces, keeps whole characters that fit and returns the number of bytes left out. NV_MASKED draws dots, NV_READ_ONLY refuses edits. Send these commands only to the focused field. ui_edit uses NvEdit operations with extend equal to one for selection movement or zero otherwise. ui_read returns committed UTF-8 for a live control. Pass NULL and capacity zero for the byte count, then provide writable storage of that size. A short buffer returns NV_CAPACITY without modification.

```python
from bindings.python.nativyra import Edit, Event, Rect, Ui

with Ui("target/debug/nativyra_ffi.dll") as ui:
    field = ui.text_input("İşlem")
    ui.bounds(field, Rect(0, 0, 200, 40))
    ui.input(Event.FOCUS, field)
    ui.edit(field, Edit.SELECT_ALL)
    ui.preedit(field, "東京")
    assert ui.read(field) == "İşlem"
    ui.insert(field, "東京")
    assert ui.read(field) == "東京"
```

The C++ wrapper exposes text_input, edit, preedit, insert and read. The .NET equivalents are TextInput, EditField, Preedit, Insert and Read. Use bindings and native libraries built from the same preview revision. Native OS events and clipboard actions remain the host's responsibility.

## Layout, form controls and events

These calls were added to v1 without changing earlier ones. A library that is older than the header lacks the new symbols and answers NV_INVALID to new kinds.

- **ui_layout** lets the parent arrange a control. Clear an NvLayout, set size to sizeof(NvLayout) and change what differs. NV_FORM is a grid with a column for captions and one for controls. A null pointer returns the control to ui_bounds.
- **ui_arrange** applies layouts for a physical window size. Call it before input when something changed. ui_paint does the same.
- **ui_text** also creates links, check boxes, switches, radio groups, tab bars, combo boxes, menus and dialogs. Lists take one item per line. NV_TEXT_AREA creates a field with several lines that holds up to 1 MiB. **ui_number** creates sliders, number fields and progress bars. Give controls without a text of their own a name with NV_NAME.
- **ui_get** and **ui_set** access the state as a double, see NvProperty. ui_set returns NV_INVALID for a property that the control does not have. NV_SELECTED and NV_PART read as -1 for controls without items or progress.
- **ui_key** takes keys that no text field used and returns zero in value if the UI had no use for one either. **ui_wheel** scrolls the area at the pointer. **ui_tick** returns the milliseconds until it wants to be called again, which tooltips need.
- **ui_event** returns changes made by the user, one at a time. A button reports its activation there and in the result of ui_input, so handle only one of both.

```python
from bindings.python.nativyra import Arrange, Display, Event, EventKind, Part, Ui

with Ui("target/debug/nativyra_ffi.dll") as ui:
    page = ui.group()
    ui.layout(page, Arrange(Display.FORM, gap=8, padding=16, width=Part(1)))
    volume = ui.slider(0, 10, 1, 5)
    ui.name(volume, "Volume")
    for child in (ui.label("Volume"), volume):
        ui.parent(child, page)
        ui.layout(child, Arrange())
    ui.arrange(400, 300)
    ui.input(Event.FOCUS, volume)
    for event in ui.events():
        if event.kind == EventKind.CHANGED:
            print(event.value)
```
