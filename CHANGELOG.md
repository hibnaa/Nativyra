# Changelog

## Unreleased · 0.1.0-dev.1

### Breaking

- Labels that do not fit end in an ellipsis instead of shrinking. Call `Ui::set_overflow` with `Overflow::Fit { minimum }` to shrink down to a size.
- Presentation errors are typed (`PresentError`) by the reaction they need.
- `Edit`, `Event` and `Kind` are non-exhaustive, `RowContent` gained `cells` and `MenuItem` gained fields. Use `..Default::default()`.
- A wheel turned with Shift scrolls horizontally. Table rows are announced as rows instead of list items.
- Building needs Rust 1.98 or newer.

### Conversations and documents

- Added `Feed`, a list whose rows have any height. Only rows near the visible part exist as controls. The visible rows stay in place while others change, and it can follow its end.
- Added the crate `nativyra-markdown`: text, lists, tasks, quotes, tables and code with colors as native controls. Text that arrives bit by bit replaces only the last block. Formulas appear in their source form.
- `Span` gained `link` and `background`. Links in rich text are followed by pointer, or by Tab and Enter, and report `Event::Followed`. **Breaking** for code that lists every field of `Span`.
- Text areas can grow with their text (`Ui::set_lines`) and submit with Enter (`Ui::set_submits`).
- Added the feature `images` with `Image::decode` for PNG, JPEG, GIF and WebP and `Image::to_png`. Pasting a picture or files into a text field reports `Event::PastedImage` and `Event::PastedFiles`.
- Added `Window::open_address` for web and mail addresses. Others are refused.
- Added the template `chat`.

### Tables, tools and idle cost

- Tables select several rows, scroll sideways, resize and pin columns, edit cells in place, copy, and have rows of their own height. Rows are known by keys, so a selection survives sorting and filtering. `Table::show` fills only what changed. `Table::draw` keeps working.
- Fixed dragging the border of a column, which stopped after the first movement of the pointer.
- Added `Renderer::Adaptive`, which uses the GPU only while there is much to draw. An idle window needs about 5 MiB, no video memory and no wakeups.
- Windows: a minimized or hidden window gives the GPU back after five seconds. Windows appear before the graphics driver is loaded.
- Windows: fixed a frozen picture after falling back from the GPU to the CPU.
- Added an inspector (feature `inspector`, Ctrl+Shift+I), eight templates with `tools/new_app.py`, and a feature for each graphics API.
- Added `tools/bench/run.py` to measure and compare with one command, and `tools/bench/portable.py` to test graphics on other computers.
- Cached labels are drawn without allocating, and the CPU paints text about twice as fast.

### Layout and controls

- Added a retained layout tree with rows, columns, grids, stacks, scroll areas, sizes from content and right-to-left mirroring.
- Added check boxes, switches, radio groups, tab bars, combo boxes, sliders, number fields, progress bars, splitters, links, trees, images and icon buttons.
- Added menus with submenus, tooltips, dialogs with default buttons, an event queue and a compact form builder.
- Added borders, gradients, shadows, images, lines and polygons for controls and drawn content.
- Text fields hold up to 4096 bytes and gained undo, word keys, masked and read-only modes and cleaned pasting. Double and triple clicks select a word or everything.
- Added a multi-line editor for up to one MiB, a text scale for all controls and character positions for assistive technology.
- Added rich text with bold, italic, underlined, struck, monospaced and colored parts, and wrapped paragraphs.
- Menus that are taller than the window scroll.
- Fixed stale pixels of a control that loses hover or press to a modal group.

### Desktop

- Added several windows per application, message boxes, file dialogs, a notification area icon, animation frames, timers and transitions.
- Applications can answer requests to close a window and to end the session, and save state after a panic.
- Report system contrast, text size and motion preferences. Support touch, pens and the wheel settings of the system.
- Linux: another program on D-Bus can no longer end the accessibility connection with an unknown header field (RUSTSEC-2026-0724), and messages can no longer use up memory (RUSTSEC-2026-0741). zbus is 5.19.3 or newer, without a patched copy.
- Report clipboard failures and missing Linux libraries instead of ignoring them or panicking.
- `WindowOptions::renderer` chooses between GPU and CPU drawing.

### Performance and reliability

- Large scenes no longer switch a window to CPU drawing for good. The atlas grows by pages and keeps images in place across frames.
- Text is stored as 8-bit coverage that all colors share, and text caches drop single entries instead of everything.
- All windows share one graphics device. Covered windows are not drawn, and CPU windows present only what changed.
- Controls live in an arena with tree links, so that removing one no longer costs time for all others.
- Assistive technology receives only changed nodes.

### Foreign interfaces and packages

- Added layout, form controls, pop-ups and an event queue to the v1 interface and to the C++, Python and .NET wrappers.
- A context is retired after a panic, and contexts of a thread share font data.
- Windows packages need no Visual C++ runtime and contain third-party license texts.
- CI covers ARM64, dependency advisories, GPU tests on software adapters and a window on Linux.

### Earlier in this version

- Added theme-aware drawn content inside controls, ellipsis for long text, highlight ranges and flat buttons for tables and charts.
- Added panels, modal groups, a pop-up menu, a draggable scroll bar and accessible roles for tabs, rows, toggles and progress.
- Added a virtual table with sortable headers, selection and keyboard steps, text field placeholders and pointer hover events.
- Fixed text ignoring the opacity of its color, which made disabled labels look enabled.
- Text fields accept values set by assistive technology.
- Added key modifiers, secondary clicks, pointer drags, file drops, clipboard requests, system theme notifications, window icons and preferred fonts to the desktop host.
- **Breaking:** `WindowOptions` gained `font` and `icon`, `Style` gained `Flat`, `Input` gained `Secondary` and `Response` gained `secondary` and `outside`. Use `..Default::default()` when constructing `WindowOptions` or `Response`.
- Focus rings now appear only after keyboard navigation. Ctrl+C without a selection and Escape without a composition reach the application while a text field has focus.
- Reuse alternating Vulkan atlas pairs, cap outstanding draws at three and report draw and wait percentiles in GPU soak traces.
- Limit overlapping large Vulkan atlas allocations during rapid resizing. Replacement can now wait for GPU completion.
- Retry GPU presentation once on a fresh device, rebuild surfaces on resume and add opt-in hardware recovery and memory tests.
- Overlapped desktop font discovery with window creation and added separate first-presentation timing and GPU memory checkpoints.
- Reduced GPU atlas reallocations when large and small scenes alternate.

- Introduced a Rust workspace with independent geometry, layout, rendering, UI, desktop and foreign interface packages.
- Added constrained stacks, uniform grids and fixed-height visibility queries.
- Implemented CPU dirty-region painting and optional GPU instancing over a shared scene with clipped images and shaped text.
- Added a native calculator with keyboard, pointer and accessibility actions, checked decimal arithmetic and three themes.
- Added a preview layout ABI, Python wrapper, C/C++ client tests, desktop CI and benchmark harness.
- Reduced GPU startup reservations and added a Windows process and GPU memory profiler.
- Deduplicated atlas images and skipped unchanged uploads while releasing oversized textures.
- Added dynamic clipped groups, safe removal, focus recovery and incremental software painting.
- Added transactional text signals, bidirectional binding and automatic listener cleanup.
- Added fixed-height widget recycling, desktop wheel events and a UTF-8 line navigator.
- Exposed thread-owned UI trees, input and CPU frames to C, C++ and Python.
- Added Unicode single-line editing, native IME routing, text clipboard shortcuts and search in Lines.
- Measured intrinsic text size and avoided rasterizing oversized intermediate labels.
- Added wrapping flow layout with fractional gaps, track caps and responsive search controls.
- Added a header-only C++17 UI wrapper and CTest clients on all desktop CI targets.
- Added cancellable background workers and compact indexed search in Lines.
- Added .NET 10 bindings for layout, UI ownership, input and caller-provided pixel storage.
- Added inherited style overrides for groups and individual controls.
- Added capture and bubble activation hooks and persistent logical row highlighting in Lines.
- Exposed single-line editing, composition previews and checked UTF-8 reads in all four foreign clients.
- Added local Windows preview packaging with archive verification and SHA-256 manifests.

No stable ABI, public packages or supported production release yet.
