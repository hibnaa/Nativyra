# Project memory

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

## Handoff

The initial desktop slice is implemented. See PLATFORM_SUPPORT.md for precise limits. Windows 11 Pro build 26300, Rust 1.100.1 MSVC, Ryzen 5 5600 and RTX 4060 were used locally. The Rust guide snippet compiled. The generated API index built. Offscreen calculator frames were inspected in all three themes. The repository originally had a user-local untracked AGENTS.md, which was left intact.

Key dependencies are pinned in Cargo.lock. Default desktop uses winit 0.30, softbuffer 0.4, AccessKit, COSMIC Text 0.19 and optional wgpu 27. The calculator alone uses rust_decimal. The layout library has no graphics dependencies. CPU drawing was implemented before the window host to establish a portable reference.

1. Investigate process memory under GPU initialization and atlas churn. See BENCHMARKS.md for the 22.61 MiB CPU and 264.43 MiB automatic working sets observed in one short sample. Move font discovery and pipeline preparation off the critical path. Profile with repeated open/close and suspension.
2. Add dynamic tree ownership and invalidation, stable generational control IDs, removal during capture and keyboard focus recovery. Verify event-loop embedding and headless lifecycle tests before exposing UI handles.
3. Implement scroll recycling over visible_rows, intrinsic text measurement, editable text and IME. Qualify native windows and assistive tech on Linux and macOS. Desktop CI only runs headless checks and builds.
4. Expand state and binding coverage after lifecycle tests. C and Python currently expose pure layout only. No production tag or public distribution has been made.

The final code matrix at 55e7445 passed on Ubuntu, macOS and Windows (Actions run 50078524522). Documentation-only commits are excluded from topic CI.

## GPU startup
Measured native device controls, DX12 allocator blocks, WDDM and first-frame payloads in BENCHMARKS.md. Windows desktop now initializes Vulkan first unless explicitly overridden and tries remaining backends on initialization error. MemoryUsage cut automatic first-present working set from 263.41 to 132.26 MiB on this host. Both hardware readbacks and three release UIA paths passed. Profile swapchain and long-term churn separately. Continue with atlas reuse and dynamic control lifetimes.

Atlas now tracks weak image identities, reuses unchanged placements and shrinks textures of at least 4 MiB when more than four times oversized. Repacking test, hardware pixel comparison on both APIs and release calculator UIA passed. Alternating large and tiny scenes may still trigger allocation churn.

## Dynamic control ownership

Added nested groups, removal, foreign and stale ID rejection, capture cancellation, focus recovery, style mutation and age-one CPU damage. Headless tests compared incremental and full pixels at 125% DPI. Release UIA passed all three modes. Current CPU microbenchmark p50 full 1733.3 µs and dirty 4.2 µs. Scene creation is still full. Follow with data binding and virtualized rows.

Calculator history and live result now use transactional text signals. Rebinding, bidirectional propagation, teardown, invalid batches and native UIA passed on Windows. General computed signals and cross-thread dispatch remain open.

Fixed-height VirtualList recycles control and string storage, issues fresh IDs on reassignment and retains overlapping identities. One thousand jumps across one million rows stayed within eight controls for a five-row viewport and one overscan. Windows release Lines passed wheel, End and UIA activation on line 1,000,000. Calculator UIA passed again. Variable-height rows and offscreen accessibility navigation remain open.

Preview C ABI and Python now exercise host-driven UI contexts, UTF-8, groups, removal, activation and full CPU frames. Windows C11, C++17 and Python tests passed, including worker-thread rejection. The release DLL grew to 2,343,424 bytes with text rendering. Layout-only clients still have the Rust layout crate. Foreign presentation and state APIs remain open.

Single-line editing shipped in Rust with COSMIC geometry, grapheme movement, selection, separate IME composition, signals and clipboard commands. Windows release Lines passed Tab, typing, correction, Enter search and million-line navigation. IME and clipboard behavior were tested in-process with synthetic input and an isolated clipboard. Actual OS composition and clipboard interoperability need manual qualification.

Text::measure and fitted labels now shape before deciding whether to rasterize oversized candidates. At most 128 rejected width entries. Regression covers a source wider than the image limit, repeated cache hits and the final allocation.

Flow layout uses weighted Stack placement per row. Windows release Lines now wraps the search field below the status at narrow widths. UI Automation confirmed that the field moved and retained the search query. CPU-only release calculator also passed UIA without a GPU dependency.

C++17 scoped UI clients and C layout checks passed with GCC 15.2 and MSVC 19.51 on Windows. CTest now runs on all desktop CI jobs. The wrapper test exercises 1,000 create/remove/destruct cycles, stale IDs, exception mapping and pixel changes.
