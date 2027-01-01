# Project memory

## Initial implementation history

Initial repository contained an Apache-2.0 license, Cargo ignore rules and a short description. Decisions and risks are in ARCHITECTURE.md. See ROADMAP.md for delivery gates. The initial development host is Windows x86-64 MSVC with Rust 1.100.1. No prior tests or performance baseline existed.

Foundation built on Windows MSVC. Five unit tests passed for DPI, scheduling, constrained stacks, nested grids and fixed-row range math. No row recycling yet.

CPU scene, dirty-region paint and optional COSMIC Text labels passed pixel, clipping and system font cache tests on Windows. Labels are single-line. Font discovery is synchronous. Bitmap budget excludes live scene references and internal font data.

First native CI matrix passed at 0f6c27f. Added optional wgpu 27 backend. Windows RTX 4060 Vulkan driver 621.47 passed explicit 64x32 RGBA hardware readback vs CPU with tolerance 2 per channel. Atlas contents are uploaded each frame. Device loss and non-Vulkan adapters still need qualification.

Retained label/button controls own stable append-only indices per Ui. Focus, disabled and activation routes plus AccessKit semantics passed headless tests. No dynamic deletion, nested propagation or native screen reader validation yet.

Desktop host uses winit Wait, AccessKit event proxy and softbuffer with optional GPU. Windows build and headless tests passed. Window smoke checks follow with the calculator. No multi-window driver yet.

Calculator uses checked decimal operations and live result semantics. Windows UI Automation invoked 7 × 6 and read 42 in debug with CPU forced and with default GPU, twice. Twelve automatic Rust tests passed. Long labels reshape to fit. CI at f2138e0 passed all three desktop runners.

The opaque CPU span change initially failed for r=0.25 near a fractional top. Fixed the coverage guard and kept the regression test. Full synthetic 1,000-quad CPU median went from 5753.6 to 1728.8 microseconds on the same host. BENCHMARKS.md contains context. Fourteen Rust tests passed locally including the explicit Vulkan test.

Stateless layout exports were moved forward to test cross-language struct layout and error handling without committing to a widget ABI. See ABI.md. Windows x64 GCC, G++, Python 3.11 ctypes and all 15 Rust tests passed. Full UI bindings are still pending.

GitHub Actions at cb22483 passed Windows, Linux and macOS. Hardware readback passed on both Direct3D 12 and Vulkan after adding backend selection. Windows UI Automation passed three release paths including automatic fallback with an unavailable backend. Actual device-loss injection remains pending.

## Original desktop environment

The initial desktop slice is implemented. See PLATFORM_SUPPORT.md for precise limits. Windows 11 Pro build 26300, Rust 1.100.1 MSVC, Ryzen 5 5600 and RTX 4060 were used locally. The Rust guide snippet compiled. The generated API index built. Offscreen calculator frames were inspected in all three themes. The repository originally had a user-local untracked AGENTS.md, which was left intact.

Key dependencies are pinned in Cargo.lock. Default desktop uses winit 0.30, softbuffer 0.4, AccessKit, COSMIC Text 0.19 and optional wgpu 27. The calculator alone uses rust_decimal. The layout library has no graphics dependencies. CPU drawing was implemented before the window host to establish a portable reference.

The final code matrix at 55e7445 passed on Ubuntu, macOS and Windows (Actions run 50078524522). Documentation-only commits are excluded from topic CI.

## GPU startup

Measured native device controls, DX12 allocator blocks, WDDM and first-frame payloads in BENCHMARKS.md. Windows desktop now initializes Vulkan first unless explicitly overridden and tries remaining backends on initialization error. MemoryUsage cut automatic first-present working set from 263.41 to 132.26 MiB on this host. Both hardware readbacks and three release UIA paths passed. Profile swapchain and long-term churn separately. See below for atlas reuse and control lifetimes.

Atlas now tracks weak image identities, reuses unchanged placements and shrinks textures of at least 4 MiB when more than four times oversized. Repacking test, hardware pixel comparison on both APIs and release calculator UIA passed. Alternating large and tiny scenes may still trigger allocation churn.

## Dynamic control ownership

Added nested groups, removal, foreign and stale ID rejection, capture cancellation, focus recovery, style mutation and age-one CPU damage. Headless tests compared incremental and full pixels at 125% DPI. Release UIA passed all three modes. Current CPU microbenchmark p50 full 1733.3 µs and dirty 4.2 µs. Scene creation is still full.

Calculator history and live result now use transactional text signals. Rebinding, bidirectional propagation, teardown, invalid batches and native UIA passed on Windows. General computed signals and cross-thread dispatch remain open.

Fixed-height VirtualList recycles control and string storage, issues fresh IDs on reassignment and retains overlapping identities. One thousand jumps across one million rows stayed within eight controls for a five-row viewport and one overscan. Windows release Lines passed wheel, End and UIA activation on line 1,000,000. Calculator UIA passed again. Variable-height rows and offscreen accessibility navigation remain open.

Preview C ABI and Python now exercise host-driven UI contexts, UTF-8, groups, removal, activation and full CPU frames. Windows C11, C++17 and Python tests passed, including worker-thread rejection. The release DLL grew to 2,343,424 bytes with text rendering. Layout-only clients still have the Rust layout crate. Foreign presentation and state APIs remain open.

Single-line editing shipped in Rust with COSMIC geometry, grapheme movement, selection, separate IME composition, signals and clipboard commands. Windows release Lines passed Tab, typing, correction, Enter search and million-line navigation. IME and clipboard behavior were tested in-process with synthetic input and an isolated clipboard. Actual OS composition and clipboard interoperability need manual qualification.

Text::measure and fitted labels now shape before deciding whether to rasterize oversized candidates. At most 128 rejected width entries. Regression covers a source wider than the image limit, repeated cache hits and the final allocation.

Flow layout uses weighted Stack placement per row. Windows release Lines now wraps the search field below the status at narrow widths. UI Automation confirmed that the field moved and retained the search query. CPU-only release calculator also passed UIA without a GPU dependency.

C++17 scoped UI clients and C layout checks passed with GCC 15.2 and MSVC 19.51 on Windows. CTest now runs on all desktop CI jobs. The wrapper test exercises 1,000 create/remove/destruct cycles, stale IDs, exception mapping and pixel changes.

## Current handoff

Windows local checks covered 29 automatic Rust tests across the workspace, separate DX12 and Vulkan hardware tests, CPU-only rendering, four Python tests, three CTest clients per Windows toolchain and the two release applications. See BENCHMARKS.md and PLATFORM_SUPPORT.md for scope. GitHub desktop matrices passed at 1c5bad1, b490720 and be84ab7. Later commits build on these.

1. Capture swapchain allocation traces and cold-start timing. Measure atlas thrash under alternating large images, long idle, same-process suspension and device removal. GPU timing, asynchronous font discovery and pipeline setup remain open.
2. Cache scene subtrees, support per-widget invalidation across multiple buffer ages, and add variable-height virtualization with offscreen accessibility navigation. Current controls store absolute logical bounds and use insertion order.
3. Qualify native IME, clipboard and screen readers per platform. Add undo, multiline editing, pinned-font visual baselines and full editing semantics. Move initial file loading and indexing off the event thread.
4. Extend signals beyond text, extend worker dispatch and route multi-window input. Extend the preview ABI with lists, semantics, state, presentation and event delivery before additional language ports.
5. Keep the remaining roadmap gates for styling, motion, services, platform coverage, stress, security and release. There is no stable release or public distribution.

Added typed latest-request workers, target validation and event-loop wakeups. Tests cover in-flight cancellation, pending replacement, panic reporting and worker reuse. Lines searches a shared UTF-8 index on a worker. Native UIA verified both no-match and successful search. Release CI for main at e56c8e2 passed on all three desktops. GitHub cancelled the queued macOS job at c555a43 before any steps ran. Requested a rerun.

The .NET 10 binding uses generated LibraryImport stubs and explicit same-thread disposal. SDK 10.0.405 on Windows x64 passed debug and release native clients, invalid Unicode, short buffer, thread and stale handle tests. dotnet format passed. Desktop CI now runs the client.

Inherited color and radius overrides now use nearest-per-property resolution. Group damage, clipping and recycling cleanup are covered by pixel and lifecycle tests. Lines uses a scoped background and corner radius.

Activation now follows capture, target and bubble phases. Tests cover stopping and mutating the path in a handler. Lines cancels pending searches on row activation and restores the highlight by model index. Local tests covered 29 automatic Rust cases and both native applications. Worker dispatch also passed the three desktop CI jobs at 8796939.

FFI now exposes focused editing and committed UTF-8 reads in C, C++17, Python and .NET. GCC, MSVC, Python and .NET clients passed locally. One interactive Lines test timed out waiting for Edit keyboard focus. The diagnostic run and three unchanged repeats passed. Cause remains unconfirmed. The C++ rerun and the consolidated routing tree at ceb3217 passed the three desktop jobs.

The local Windows x64 preview builder includes C, C++, Python, .NET, GPU and CPU-only executables, SHA-256 manifests and an extracted client test. The script was verified on Windows with Python 3.11 and .NET 10. No package registry or public release was used.

Final Windows package and measurement checkpoint at 270fc4d. Verified SHA-256, extracted C++, .NET and Python clients, both calculator binaries and Lines. The release applications passed UIA. See docs/benchmarks/windows-gpu.md for native, allocator, resource and idle counters. The ten-second idle observation showed no measurable process CPU time increase in any mode. Long-duration and cross-device checks remain necessary.

Startup probe now separates fresh-process timing from paused WDDM samples. Seven release launches per GPU mode completed on Windows.
Desktop font enumeration overlaps window and backend startup. See docs/benchmarks/windows-gpu.md for paired startup results and limitations.

After immediate atlas shrink and regrowth, two consecutive oversized frames are required to shrink again. Alternating 1024×1024 and 512×6 requests produced two resize decisions in 40 frames. If rendering stops after one small frame, the larger allocation may persist until redraw or teardown. Uploads still depend on placement. Windows passed 30 automatic tests and explicit DX12 and Vulkan readbacks. Remaining GPU work includes driver allocation traces, long idle, suspend and loss recovery.

Windows DX12 atlas soak passed 4,768 cycles in 121.6 s. Vulkan lacks wgpu allocator reports. A diagnostic run showed private bytes falling from 466 MB to 240 MB, so Windows monitoring compares sustained growth against warmup peaks. Full hour runs pending.

Windows hardware recovery and pixel readback passed on DX12 and Vulkan. Explicit device destruction repeated three times per API, followed by offline recreation in software and hardware. Physical sleep, driver resets, and non-Windows hardware remain unverified. Native power notifications require Rust 1.98 or newer.

Paced Windows memory checks passed for Vulkan (180 s) and DX12 (90 s). NV_SOAK_BURST=1 preserves the failing 48-frame Vulkan case. See docs/benchmarks/windows-gpu.md for values and limitations. See the subsequent Vulkan follow-up below.

Windows RTX 4060 Vulkan burst failed again after 41 s at a294755. Waiting on replacement of an atlas of at least 1,048,576 pixels reduced peak live buffers and textures by about 4 MiB each. Burst and paced Vulkan passed separate hours with 718 samples each. Private bytes still rose by 26 and 29 MB from warmup to last sample. See docs/benchmarks/windows-gpu.md for residual uncertainty. Next measure resize latency, capture driver heap traces for residual growth and qualify DX12 for an hour.

Vulkan follow-up at e72bda0 on Windows RTX 4060. Bounded atlas reuse alone failed the burst budget at 2627 s. Limiting outstanding Vulkan draws to three passed 3600.83 s with 718 samples, +7.78 MB private and flat post-warmup driver heaps. See docs/benchmarks/windows-gpu.md for timing, overlapping runs and limits. Next repeat the paced hour, attribute residual host allocations and test tail latency with a presented surface.

Controls for data-heavy applications were added for the Diskara file search and disk analysis application. Drawn content is a list of pieces on an ordinary control, so clipping, damage, focus and activation needed no second widget system. Panels are found by hit testing but never become targets. Windows checks: 23 automatic Rust tests in the render and UI crates plus the unchanged FFI and layout suites, DX12 and Vulkan readbacks, calculator UIA in every mode, and Lines UIA. File drop, system theme changes and the window icon have no automated test. Known gaps: menus do not scroll, there is no horizontal scrolling, pieces are not individually accessible, text fields stay limited to 512 bytes, and the ellipsis is always at the end.

## Technical audit (2026-12-27)

The current state. Older sections above are history, and several gaps they name are closed. Of 58 findings 44 were fixed, 12 partly, and 2 not done with a reason. ROADMAP.md and the list below name what is left.

Evidence at c073be0 on Windows with an RTX 4060: 231 automatic tests, 13 GPU tests each on DX12 and Vulkan, 16 native window scenarios and the UI Automation scripts of calculator, lines, gallery and forms. CI passed on Windows and Linux (x64 and ARM64) and on macOS at 901eb02.

Worth knowing:

- GPU tests hold a process-wide lock. Many instances created in parallel crash the Vulkan loader on Linux and WARP on ARM64, without our code being involved. Applications share one device through Gpu::share.
- winit, wgpu and accesskit versions belong together. zbus cannot move to 6.9.0 before accesskit does, so third_party/zbus is 5.19.0 with the fix for RUSTSEC-2026-0724 carried back. cargo-deny does not match advisories against local copies: watch zbus releases for further fixes.
- WSLg's compositor crashes with software presentation on Wayland (PLT-03). Judge Wayland on a real desktop.
- Partial redraw on the GPU was examined and left out: the swapchain dominates, not drawing.

Next:

1. Remove third_party/zbus as soon as accesskit_unix depends on zbus 6.9 or newer. third_party/README.md lists the steps.
2. Qualify AMD, Intel, macOS and Wayland desktops, screen readers, touch and physical sleep.
3. Signing, installer and package registries need the owner.
4. Spans of a text area do not follow edits. Texts over 1500 lines reach assistive technology in part. Tooltips have one line. The older Menu type cannot open submenus.
5. Text areas are in the C interface, rich text is not.

## Second optimization round (2026-12-27)

The current state. BENCHMARKS.md has the main results. The reports, raw logs and comparison programs of both rounds (docs/audits, 210 files) were removed from the tree afterwards. They remain in the history at 049f5a6. Keep such output out of the repository: put results in BENCHMARKS.md and open work in ROADMAP.md. Three states were measured in turns on one Windows machine with an RTX 4060: 082bcc0, 9aa89f0 and this round.

Evidence: 260 automatic tests, 13 GPU tests each on Vulkan, DX12 and GL, device recovery with 30 changes between GPU and CPU, 16 native window scenarios and two-minute memory checks. CI passed on Windows and Linux (x64 and ARM64) and macOS at 9fb4272.

Worth knowing:

- A window that a flip-model swapchain presented to never shows GDI drawing again. The GPU draws on a child window for that reason (ADR 010).
- Winit does not report hidden windows on Windows. The platform crate watches WM_WINDOWPOSCHANGED.
- Whether a loop is vectorized can depend on the rest of the program. The blending loops in paint.rs are not inlined for that reason. Measure inside a program with a window too.
- A program that always shows new text grows to about 20 MiB. That is the text cache, not a leak.
- counts.json holds allocation counts that CI compares. Update it with `python tools/bench/run.py --groups tree data table --repeats 1 --save docs/benchmarks/counts.json` only for a reason stated in the commit.
- Lint for Linux from Windows: `cargo clippy --target x86_64-unknown-linux-musl --workspace --all-targets --all-features`.

Next:

1. The owner decides whether `Renderer::Adaptive` becomes the default. `Auto` still wakes up about 228 times a second while visible on Vulkan.
2. Run check.cmd from tools/bench/portable.py on AMD and Intel.
3. About 7 handles (Vulkan) remain each time the GPU is released. Most are named objects of nvspcap64.dll, the recorder of NVIDIA. Measure on a machine without it.
4. Shadows are cut at the bounds of the parent.
5. Miri and runs of several hours were not repeated in this round.

## Content for conversations (2027-01-01)

Made so that SourceChat, a Tauri program of the owner, can move to Nativyra. Its backend would stay and its interface would be written anew. That has not begun. See ADR 013 and 014, the template chat, and the open points in ROADMAP.md.

Worth knowing:

- Feed computes places from a row on screen, never from the top, because the average height changes all the time.
- The offset is recorded before a layout. Otherwise content that shrinks looks as if the user had scrolled up, and following the end stops.
- Opening a browser and pasting from the real clipboard were not tested by machine or hand. Tests cover the check of addresses and decoding.
