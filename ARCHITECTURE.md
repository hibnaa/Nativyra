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

Use a process-wide checked u64 generation as the control and AccessKit key. Storage is a per-Ui map and a separate ordered list. Reclaim storage independently of generations. Iterative ancestor walks share clipping and enabled state across drawing, hit testing and semantics. Subtree removal cancels capture and moves focus to the next eligible control. Painting accumulates a conservative union. A changed palette or viewport invalidates the framebuffer. GPU draws and semantic snapshots still traverse the scene.

## ADR 005 · UI state and foreign ownership

Keep a reverse index of text signal subscribers. Validate a whole batch before propagation and merge damage across subscribers. Editing keeps preedit outside committed state. Recycled rows get new identities and detach from previous signals before reuse. The UI ABI uses an owner-thread registry and separate opaque context and control IDs. Copy borrowed UTF-8 inputs into Rust and copy completed CPU frames to caller storage. This keeps allocator ownership local and avoids retaining language-runtime callbacks. See ABI.md for limits.

### Desktop GPU recovery

The loss callback holds a weak window reference and requests a redraw. The host drops the old swapchain before retrying the same scene on one new device. A second failure forces a full software repaint. CPU mode is sticky until resume, which honors the original backend preference. Windows and macOS use rightkit-power notifications in addition to winit lifecycle events. Other hosts rely on winit and presentation failures. A power resume keeps the UI and window, clears transient input and defers recreation until a drawable viewport exists.

On Windows run `cargo test -p nativyra --lib hardware_recovery -- --ignored` with WGPU_BACKEND set to dx12 and vulkan separately. For manual qualification suspend with an edited Lines search field, wake, verify a redraw without input, preserved search and working keyboard input. Repeat minimized, restore and resize, then repeat with software forced.
