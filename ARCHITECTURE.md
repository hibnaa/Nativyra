# Nativyra architecture

The roadmap tracks delivery. This document describes the intended boundaries.

## ADR 001 · Native core and ownership

Use Rust 2024 and a Cargo workspace. C++ would integrate directly with many platform SDKs and provide mature native tooling. Both can emit a native library with a C entry point. Rust lets us express exclusive mutation of the UI tree and framebuffer and reject many lifetime errors in safe code. Its costs include generic code growth, compilation time and a separate C facade. Measure package sizes and FFI costs before freezing that facade. Retain the repository's Apache-2.0 license.

Keep geometry and scheduling independent of OS handles. The UI thread owns the retained tree, routes input, resolves layout and commits scene changes. Workers must post owned data with a target identity and cancellation generation. No application callback under an engine lock. A host may drive the same state machine without surrendering its event loop.

Keep Rust types private across the [foreign boundary](https://doc.rust-lang.org/nomicon/ffi.html). Plan versioned C symbols, fixed-width IDs with stale-handle checks, explicit ownership and thread errors, UTF-8 slices, event draining and batched updates. Avoid pinning GC objects through stored raw callbacks. Contain unwinding and validate sizes before allocation. Freeze a version only after cross-language lifecycle and compatibility tests.

## ADR 002 · Window, pixels and text

Use [winit](https://docs.rs/winit/0.30.13/winit/) for native window events, [softbuffer](https://docs.rs/softbuffer/0.4.8/softbuffer/) for software presentation, and optional [wgpu](https://docs.rs/wgpu/latest/wgpu/) for device selection, swapchains and shader execution. Maintaining separate D3D12, Metal, Vulkan and GL implementations would multiply recovery and validation work. Revisit D3D11 and GLES for coverage gaps. No browser target or browser runtime is required.

Nativyra owns geometry, hit testing, widget semantics, paint order, rendering algorithms and invalidation. Layout uses logical pixels. Convert to physical pixels at paint and accessibility boundaries. Retain CPU-side scene data across device loss. A dirty frame may require full presentation even if only a small region changed. Do not spin while minimized or idle.

Use [COSMIC Text](https://docs.rs/cosmic-text/0.19.0/cosmic_text/) for font discovery, shaping and glyph rasterization. Keep fonts and glyphs out of layout-only consumers. System fallback varies by machine. Test text with pinned redistributable fonts before claiming script coverage. Editing will require grapheme-aware operations, IME composition and bounded history, with a rope evaluated for large files.

## ADR 003 · Interaction and access

Semantic roles, names, bounds, focus and allowed actions derive from the same widget identities as hit testing. Route assistive actions through normal activation. [AccessKit](https://docs.rs/accesskit_winit/0.34.3/accesskit_winit/) is the desktop adapter. Screen reader verification remains a per-platform gate. Event-driven redraw, CPU operation and keyboard access belong in the first application.

## Risks

- Platform callbacks may arrive after suspension. Recreate surface state on resume and test real device loss.
- Font discovery and pipeline compilation can delay first paint. Measure cold and warm paths separately.
- Transitive licenses and binary size require per-target review. Keep graphics optional and check the lockfile.
- Avoid unbounded caches and arbitrary asset decoding in the UI thread. Establish explicit budgets before external asset support.
- A small example cannot settle public ABI or tree lifetime design. Exercise dynamic insertion, removal, focus recovery and recycling first.

## ADR 004 · Dynamic controls

Use a process-wide checked u64 generation as the control and AccessKit key. Storage is a per-Ui arena, see ADR 006. Reclaim storage independently of generations. Iterative ancestor walks share clipping and enabled state across drawing, hit testing and semantics. Subtree removal cancels capture and moves focus to the next eligible control. Painting accumulates up to four separate rectangles. A changed palette or viewport invalidates the framebuffer. The GPU always draws the whole frame, because one draw call costs it microseconds and partial redraw would need a persistent target.

## ADR 005 · UI state and foreign ownership

Keep a reverse index of text signal subscribers. Validate a whole batch before propagation and merge damage across subscribers. Editing keeps preedit outside committed state. Recycled rows get new identities and detach from previous signals before reuse. The UI ABI uses an owner-thread registry and separate opaque context and control IDs. Copy borrowed UTF-8 inputs into Rust and copy completed CPU frames to caller storage. This keeps allocator ownership local and avoids retaining language-runtime callbacks. See ABI.md for limits.

## ADR 006 · Tree storage

Controls live in slots of an arena with parent, child and sibling links, plus one linked list for paint, tab and hit order. That order stays creation order, independent of the tree. Slots are reused, identities never. The former map and order vector made every removal and every recycled row scan all controls, so removing 10,000 controls one by one took seconds. Traversals are iterative, inherit clip, theme and enabled state from parent to child, and skip subtrees that cannot be visible. Safe Rust only.

Accessibility changes are recorded per control, apart from pixel damage. A name can change without a redraw, and one changed control does not rebuild the whole semantic tree.

## ADR 007 · Text and image caches, atlas

Caches must never drop what the current or previous frame used. Clearing a full cache turned one label too many into a complete re-rasterization on every frame. Entries carry the frame of their last use. Only idle entries are evicted, so a large working set costs memory instead of time.

Single-color text is stored as 8-bit coverage and tinted when drawn. Color glyphs stay RGBA. Both kinds have their own atlas sheets of several pages. An image keeps its place while it is in use, so scrolling uploads only new rows. Images larger than a page are split into tiles. The atlas budget is fixed, and a scene beyond it returns `PresentError::Limit`.

## ADR 008 · Platform crate

Win32 services that winit does not offer are in nativyra-platform. It is the only desktop crate that may use unsafe code, each block states why it is sound, and all public functions are safe. It uses windows-sys with a small set of features instead of a convenience crate, because the previous power crate enabled most of the windows crate and added about 39 % to a clean build. Blocking system dialogs and the tray menu run on their own threads and answer through events.

## ADR 009 · Limits of the application trait

Application has three required methods. New methods need a default and must answer a question that the host asks synchronously, such as whether a window may close. Everything that only informs the application is a variant of the non-exhaustive Event enum. Everything the application asks for is a method of the Window handle.

### Desktop GPU recovery

The renderer reports why a frame failed, and the host reacts to each reason:

- **Surface**: nothing is wrong with the device. The frame is skipped and retried with increasing delays. If this lasts for about 15 seconds the device is rebuilt.
- **DeviceLost**: the host drops the old swapchain and retries the same scene on one new device. A second failure continues in software.
- **Limit**: a new device would fail in the same way, so the window continues in software and tries the GPU again later or after a resize.

A resume honors the original backend preference again. The loss callback holds a weak window reference and requests a redraw. Windows uses a window subclass and macOS uses rightkit-power for resume notifications in addition to winit lifecycle events. Other hosts rely on winit and presentation failures. A power resume keeps the UI and window, clears transient input and defers recreation until a drawable viewport exists.

On Windows run `cargo test -p nativyra --lib hardware_recovery -- --ignored` with WGPU_BACKEND set to dx12 and vulkan separately. For manual qualification suspend with an edited Lines search field, wake, verify a redraw without input, preserved search and working keyboard input. Repeat minimized, restore and resize, then repeat with software forced.

## ADR 010 · A child window for the GPU

After a flip-model swapchain presented to a window, Windows never shows anything drawn there in memory again, even when the swapchain is gone. Screen pixels proved it for Vulkan and Direct3D 12. The GPU therefore draws on a child window (`nativyra_platform::Canvas`), which lets input through. Removing it brings back the CPU picture.

This makes changing over cheap enough to use often. The CPU draws the first frames while the driver loads, a window that is minimized or hidden for five seconds gives its swapchain back and the last one the device, and `Renderer::Adaptive` uses the GPU only while there is much to draw. Driver threads wake up as long as a device exists, so releasing it is the only way to a quiet process. `Auto` keeps the GPU while the window is visible. Other systems keep the swapchain on the window itself.

## ADR 011 · Rows are known by a key

A table refers to rows by a `u64` key instead of a position. Selection, current row, open editor, heights and controls on screen belong to keys and survive sorting, filtering and changed data. Selected keys are kept as runs, so everything is one entry. The application sorts and filters and hands over the order.

## ADR 012 · One feature for each graphics API, and an inspector on top

`dx12`, `vulkan`, `metal` and `gles` can be chosen one by one, `gpu` means all. CI lints builds with one and with none. The inspector is a feature too. It paints over the finished scene instead of adding controls, so that it does not change what it shows, and programs without the feature contain nothing of it.

## ADR 013 · Rows of unknown height are held in place by the layout

The height of a message is known only after its text was laid out. A feed therefore estimates rows that were never shown by the average of the others. Estimates are wrong, so after each layout the scroll area moves its offset until a row that was visible before is where it was. Only then is a frame drawn. The desktop repeats layout and filling before it draws, so new rows are not a frame late.

## ADR 014 · Markdown is a crate of its own and trusts nothing

Markdown is made of public controls only, so the core stays small and programs without it contain no parser. Blocks are compared with the ones on screen, and only those that differ change. Code is colored by words, strings, numbers and comments instead of grammars, which would add megabytes. Text can come from strangers: nothing is loaded, nesting is limited, and addresses are checked where they are opened.
