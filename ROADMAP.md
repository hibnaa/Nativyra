# Delivery plan

Each milestone requires a build, lint, targeted regression tests, a support record and review before proceeding. See PROJECT_MEMORY.md for the actual checkpoint. Sequence follows dependencies. A thin desktop application exercises input, semantics and CPU output early so GPU work has a reference. Bindings follow validated ownership.

1. **Foundation** — geometry, logical / physical conversion, frame scheduling, independent layout crate, deterministic constraints and virtual range tests. Check zero sizes and fractional scale. Set up desktop CI.
2. **Native host** — event-driven desktop window, resize, suspension, redraw, keyboard and pointer handling. Verify a real process and headless host API. Add multi-window ownership and embedding tests.
3. **Rendering** — CPU reference and instanced GPU pipeline sharing primitives. Compare readback, test fallback, device loss and resume. Add damage, nested clipping, atlases, effects and resource budgets.
4. **Layout and text** — nested stacks, flex, grid, intrinsic sizing, anchors, wrapping, scroll recycling and incremental invalidation. Validate bidi, shaping, fallback fonts, selection, IME and clipboard across target locales.
5. **Controls and state** — calculator as first complete interaction path. Test focus, capture, accessible actions and themes. Extend to inputs, lists, menus, forms, dialogs and custom widgets. Add transactional signals, cancellation and host dispatch.
6. **Design and motion** — inherited tokens, system preferences, high contrast, text scaling and time-based transitions including reduced motion tests.
7. **Interop** — versioned C library, headers, ABI baselines, lifecycle fuzzing and generated bindings. Port the same application to C, C++, .NET, Python, Node/TypeScript, Go, Java/Kotlin alongside Rust. Validate native idioms, async dispatch and custom rendering.
8. **Applications and OS services** — settings, files, dashboards, media gallery, text editor, downloads, chat and docking editor. Verify million-row recycling, editable grids, async assets, native dialogs and shell integration.
9. **Platform qualification** — Windows 10/11, X11, Wayland, macOS, x64 and ARM64 first. Test multiple DPI, suspend, hardware and CPU-only paths. Android and iOS follow with safe areas, touch and soft keyboards.
10. **Accessibility and tools** — manual UIA, AT-SPI and NSAccessibility audits, tree and frame inspectors, tracing, preview, hot reload and visual baselines.
11. **Hardening** — automated benchmarks from empty windows through 4K, idle, repeated open/close, rich media, animation and large documents. Report percentiles, resource counters and matched comparisons. Run stress, fuzz, memory and dependency checks.
12. **Release** — SemVer, deprecation window, compatibility suite, license inventory, signed/checksummed packages, guides and reproducible artifacts. No stable tag until support and security gates pass. Registry publication needs explicit approval.

## Checkpoint after the desktop foundation

The first GPU memory study, dynamic controls, wrapping layout, transactional text values, fixed-height recycling, single-line input and host-driven UI clients are implemented. See [project memory](PROJECT_MEMORY.md#current-handoff) for remaining work. Native composition, accessible editing, driver-reset and physical sleep qualification, full foreign presentation, additional language ports and the remaining platform and release gates above are still open.

## Checkpoint after the technical audit

Layout tree, form controls, pop-ups, multi-line editing, several windows, dialogs, motion, widget calls in the C interface and automated GPU tests are done. Open are native qualification on AMD, Intel, macOS and Wayland desktops, screen readers, physical sleep and touch, signing and installers, developer tools, further languages and a benchmark gate with thresholds.

## Checkpoint after the second optimization round

Data grid, inspector, templates, a benchmark gate for allocations, visual baselines and release of the GPU while a window is hidden are done. Next are results from AMD and Intel hardware, the decision whether `Renderer::Adaptive` becomes the default, tables in the C interface, and coverage-guided fuzzing. Smaller open items:

- The first frame with 1,500 new labels takes 33 ms because text is shaped on one thread. Try several threads and keep the change only below 15 ms without more allocations.
- Shadows are cut at the bounds of the parent.
- Columns of a table cannot be moved by dragging.
- 46 to 120 MiB of private memory remain after the GPU is released, because driver libraries stay loaded.
- The GPU is given back, and windows appear before the driver is loaded, only on Windows.
- Measure the cost per key in a text area with one MiB. Repeat runs of several hours.

## Checkpoint after content for conversations

Feed, links in text, Markdown, picture files, pasted pictures and files, and opening addresses are done. Open:

- Formulas are shown in their source form. Real rendering needs a layout for mathematics and a font with its table.
- Links in rich text have no node of their own for assistive technology.
- Code wraps instead of scrolling sideways.
- Only the first picture of an animation is shown.
- Measure Feed with many thousand rows.
