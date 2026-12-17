# Rust application guide

Use a path dependency on the desktop package, e.g. `nativyra = { path = "../Nativyra/crates/desktop" }`. Keep Cargo.lock for reproducibility. The public API is under development.

```rust
use nativyra::*;

struct Counter { button: Id, count: u64 }

impl Application for Counter {
    fn layout(&mut self, ui: &mut Ui, bounds: Rect) {
        ui.set_bounds(self.button, bounds.inset(24.0));
    }
    fn activate(&mut self, ui: &mut Ui, id: Id) {
        if id == self.button {
            self.count += 1;
            ui.set_text(id, &format!("Count {}", self.count));
        }
    }
    fn shortcut(&mut self, ui: &mut Ui, key: &Key) -> bool {
        if *key != Key::Named(NamedKey::Escape) { return false }
        self.count = 0;
        ui.set_text(self.button, "Count 0")
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut ui = Ui::default();
    let button = ui.button("Count 0", Style::Accent);
    run(WindowOptions::default(), ui, Counter { button, count: 0 })
}
```

## Ownership and events

Keep each Id with the Ui that issued it. IDs have process-wide generations. Use Ui::group and set_parent for nested clipping, path for target-to-root routing, and remove for subtree teardown. Paint and tab order follow insertion. Coordinates remain window-relative. A removed or foreign ID cannot address new controls. On resize use logical Rect values. Stacks cache their last allocation and return borrowed child rectangles. Minima can overflow a constrained parent. Use Grid::cell for uniform row-major cells.

The host owns one native window. Call run on the process main thread. Activation runs synchronously, so keep callbacks short. Shortcut returns true when the view changes. Tab and Shift+Tab navigate, Space activates focus and Enter goes to focus unless consumed by a shortcut. Set accessible names on icon buttons. Enable polite announcements on changing labels with set_live.

Set ui.theme to a Theme value. Override public RGB fields or the logical corner radius. Runtime theme changes in activation callbacks are drawn on the next requested frame. Use set_tokens on a group or control to override individual colors or corner radius. Each property uses the nearest ancestor declaration, then the window theme. Pass Tokens::default() to clear overrides. OS theme tracking is pending.

## Host-driven UI and rendering

An embedding host can depend on nativyra-ui without winit. Use Viewport::logical for pointer coordinates, then Ui::input. Route Response::activated into application code. Invalidate after a change. Provide a persistent Text cache to Ui::scene. Submit to the native GPU backend or paint into a row-major 0x00RRGGBB buffer with Scene::paint. Use take_damage once per frame for incremental painting if the previous framebuffer is intact. Use Ui::semantics for the corresponding AccessKit tree. The desktop crate demonstrates the adapter lifecycle.

For custom graphics use nativyra-render directly. Rectangles and clip bounds in Scene are in physical pixels. Supply straight-alpha RGBA pixels to Image::new and share images with Arc. Scene::blit clips without resampling. Custom semantic widget registration remains future work.

See [the calculator](../crates/desktop/examples/calculator.rs) for a complete example. Generate the current type and method index with `cargo doc --workspace --all-features --no-deps`.

## Text signals

Create a value with ui.text_signal("Ready") and pass its key to ui.bind_text(id, key). Widgets share the current string synchronously. Calling set_text on a bound control updates its peers. Use ui.publish([(key, "Done")]) for one or more writes. A batch with a foreign or dropped key returns None before applying any write. Duplicate keys use the final value. Removing a control unsubscribes it. Call drop_signal when the value is no longer needed. As with direct mutations, an embedding host schedules redraws.

## Fixed-height scrolling

Run `cargo run --release --example lines -- README.md` and use the wheel, arrows, Home, End or Page keys. The read-only navigator indexes up to one million lines of UTF-8 in memory (32 MiB file limit, 512-byte previews). The widget count tracks the viewport. Run `python tests/windows_lines.py` against a release build for interactive Windows coverage.

VirtualList::show clips fixed-height buttons inside a group. It clamps the logical offset and calls the formatter for newly materialized indices. Use refresh after changing data at existing indices. The list owns row identities and bounds. Keep selection in your model. Remove its group to dispose of all rows. Row height must be at least one logical pixel. Overscan is capped at 1024 per side and the materialized range at 16384. The host routes vertical wheel events to Application::scroll.

## Single-line input

Use ui.text_input(initial) and give the field bounds and an accessible name. Bind it with bind_text to publish committed changes. Input is limited to 512 UTF-8 bytes with no control characters or line separators. Batches containing invalid field values are rejected. Selection and cursor movement use logical grapheme boundaries. The desktop host forwards preedit separately from committed text and handles pointer placement, drag selection, Shift, Home, End, Backspace, Delete and Ctrl+A/C/X/V (Command on macOS). Clipboard failures preserve the selection. The host uses arboard text support. Linux currently needs X11 or XWayland for clipboard access.

In Lines, Tab to the search field, type a substring and press Enter for the first case-sensitive match. A background worker searches the in-memory index. Editing the query cancels the search. Pinned-font bidi tests, full accessibility text ranges, undo, multiline input and real IME qualification remain pending.

## Wrapping

Flow::arrange wraps tracks by their minima, then distributes remaining width separately on each line. Set the row height and gap in logical units. Use a clipping group for overflow. The Lines header exercises wrapping on resize. For intrinsic sizing, Text::measure returns advance and line height in physical pixels before rasterization.

## Background dispatch

Create a Worker in Application::connected using dispatcher.worker(target, closure). Store the worker in your application. Each worker uses one thread and a single pending slot. request replaces queued work, discards old results and signals cancellation to the running task. Check Cancellation::cancelled periodically. The desktop event loop wakes only for a published result. Application::wake receives the target ID if it is still live. Drain each associated worker with take, handle task panics through the returned Result, then return true if the UI changed. Drop workers when their targets go away. Drop cancels outstanding work without blocking the UI thread. Tasks should own their inputs and finish promptly on cancellation. See Lines for an example.

## Routed activation

Desktop activation follows the same target for pointer release, keyboard and AccessKit. Application::route visits ancestors in capture order, the target, then ancestors in bubble order. Its default calls activate at the target. When overriding route, call activate in Phase::Target to retain that behavior. Return Propagation::Stop to consume an event. Removing, disabling or reparenting the target stops the current route. Embedding hosts can pass Response::activated to Ui::route_activation.
