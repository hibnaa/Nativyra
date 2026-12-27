# Changelog

## Unreleased · 0.1.0-dev.1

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
