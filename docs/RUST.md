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

Call run on the process main thread. It opens the first window, see [Windows and services](#windows-and-services) for further ones. Activation runs synchronously, so keep callbacks short. Shortcut returns true when the view changes. Tab and Shift+Tab navigate, Space activates focus and Enter goes to focus unless consumed by a shortcut. Set accessible names on icon buttons. Enable polite announcements on changing labels with set_live.

Set ui.theme to a Theme value. Override public RGB fields or the logical corner radius. Runtime theme changes in activation callbacks are drawn on the next requested frame. Use set_tokens on a group or control to override individual colors or corner radius. Each property uses the nearest ancestor declaration, then the window theme. Pass Tokens::default() to clear overrides. Application::system_theme reports the desktop's light or dark preference before the first frame and after changes. The application decides whether to follow it.

## Layout and forms

Ui::build fills a group with controls that arrange themselves. Text and controls ask for the size that they need, so no bounds are set by hand.

```rust
use nativyra_ui::*;

let mut ui = Ui::default();
let page = ui.group(Rect::default());
let (name, save) = ui.build(page, |b| {
    b.heading("New contact");
    let name = b.form(|b| {
        let name = b.text_field("Name", "").id();
        b.combo_box("Group", ["Friends", "Work"], Some(0));
        b.checkbox("Send news", false);
        name
    });
    (name, b.button("Save").accent().tooltip("Ctrl+S").id())
});
ui.layout(&mut Text::default(), Viewport::new(400, 500, 1.0).unwrap());
```

Ui::set_layout gives any control a Layout: row, column, grid or stack, gaps, padding, growing and shrinking, sizes and scrolling. A group without a parent fills the window. Controls without a layout keep the bounds that the application sets, and both kinds can be mixed. Ui::set_hidden takes a control out of view, for example the content of another tab. Ui::set_direction mirrors layouts for right-to-left languages.

The user's changes are queued as Event values. Take them with Ui::next_event. In a native window Application::control receives them, and nativyra exports the type as ControlEvent. Buttons also reach Application::activate and edits Application::edited, so handle each in one place. Changes made by the application are not reported. See [the forms example](../crates/desktop/examples/forms.rs), run with `cargo run --release --example forms`.

Ui::open_menu shows a menu with submenus at a control or position, Ui::set_tooltip adds a hint, and Ui::open_dialog returns a group for the content of a dialog that blocks everything behind it. Menus and lists scroll when they are taller than the window. Ui::set_strings translates the few texts that the framework adds.

Ui::set_look adds corners, borders, gradients and shadows. Ui::image and Ui::icon_button show pictures and need a name for assistive technology.

## Host-driven UI and rendering

An embedding host can depend on nativyra-ui without winit. Use Viewport::logical for pointer coordinates, then Ui::input. Route Response::activated into application code. Send other keys to Ui::key and the wheel to Ui::wheel. Call Ui::layout before every frame and Ui::tick after input and at Ui::deadline, which tooltips need. Invalidate after a change. Provide a persistent Text cache to Ui::scene. Submit to the native GPU backend or paint into a row-major 0x00RRGGBB buffer with Scene::paint. Use take_damage once per frame for incremental painting if the previous framebuffer is intact. Use Ui::semantics for the whole AccessKit tree and Ui::semantics_update for changes. The desktop crate demonstrates the adapter lifecycle.

For custom graphics use nativyra-render directly. Rectangles and clip bounds in Scene are in physical pixels. Supply straight-alpha RGBA pixels to Image::new and share images with Arc. Scene::blit clips without resampling. Custom semantic widget registration remains future work.

See [the calculator](../crates/desktop/examples/calculator.rs) for a complete example. Generate the current type and method index with `cargo doc --workspace --all-features --no-deps`.

## Text signals

Create a value with ui.text_signal("Ready") and pass its key to ui.bind_text(id, key). Widgets share the current string synchronously. Calling set_text on a bound control updates its peers. Use ui.publish([(key, "Done")]) for one or more writes. A batch with a foreign or dropped key returns None before applying any write. Duplicate keys use the final value. Removing a control unsubscribes it. Call drop_signal when the value is no longer needed. As with direct mutations, an embedding host schedules redraws.

## Fixed-height scrolling

Run `cargo run --release --example lines -- README.md` and use the wheel, arrows, Home, End or Page keys. The read-only navigator indexes up to one million lines of UTF-8 in memory (32 MiB file limit, 512-byte previews). The widget count tracks the viewport. Run `python tests/windows_lines.py` against a release build for interactive Windows coverage.

VirtualList::show clips fixed-height buttons inside a group. It clamps the logical offset and calls the formatter for newly materialized indices. Use refresh after changing data at existing indices. The list owns row identities and bounds. Keep selection in your model. Remove its group to dispose of all rows. Row height must be at least one logical pixel. Overscan is capped at 1024 per side and the materialized range at 16384. The host routes vertical wheel events to Application::scroll.

## Rows of any height

Feed shows rows of any height, such as messages. Give it the keys of all rows with set_rows, call update to fill the ones near the visible part, and call update again on Event::Scrolled of its area. Changing a row needs no call: change its controls, or refresh to build it anew. set_follow keeps the end in view until the user scrolls away. Lists, tables and other feeds do not work inside its rows. The template chat is a complete example.

## Markdown

The crate nativyra-markdown turns Markdown into controls inside a group. Call Markdown::set with the whole text each time more of it arrives, and pass events to Markdown::control, which reports chosen links and copied code. It never loads or opens anything. Pictures appear as links, HTML and formulas as they were written. Call set_style after changing the theme.

## Single-line input

Use ui.text_input(initial) and give the field bounds and an accessible name. Ui::set_placeholder adds a hint for the empty field. Bind it with bind_text to publish committed changes. Input is limited to 512 UTF-8 bytes with no control characters or line separators. Ui::set_max_len changes the limit up to 4096. Pasted text is cleaned, and Event::Truncated of the desktop host tells how much did not fit. Ui::set_masked hides a password, Ui::set_read_only allows only selection and copying. Batches containing invalid field values are rejected. Selection and cursor movement use logical grapheme boundaries. The desktop host forwards preedit separately from committed text and handles pointer placement, drag selection, Shift, Home, End, Backspace, Delete, word steps with Ctrl, Ctrl+A/C/X/V and Ctrl+Z/Y (Command on macOS). A double click selects a word, a triple click everything. Clipboard failures preserve the selection. The host uses arboard text support. Linux currently needs X11 or XWayland for clipboard access.

In Lines, Tab to the search field, type a substring and press Enter for the first case-sensitive match. A background worker searches the in-memory index. Editing the query cancels the search. Pinned-font bidi tests and real IME qualification remain pending.

## Text areas and rich text

Ui::text_area is a field with several lines, wrapping and a scroll bar. It holds up to one MiB. Ui::rich_text shows wrapped text with Span styles that can be selected and copied. Spans do not follow edits of a text area, so set them again after Event::Edited. Assistive technology gets the positions of characters. For texts of more than 1500 lines it sees only the lines around the caret.

Ui::set_text_scale enlarges the text of all controls together with the sizes that come from it, but not sizes given in pixels. Pass it SystemPreferences::text_scale.

A Span with a link reports Event::Followed when it is clicked, or chosen with Tab and Enter. Assistive technology reads links as part of the text and does not list them. Ui::set_lines lets a text area in a layout grow with its text. Ui::set_submits makes Enter report Event::Submitted, while Shift+Enter breaks the line.

## Wrapping

Flow::arrange wraps tracks by their minima, then distributes remaining width separately on each line. Set the row height and gap in logical units. Use a clipping group for overflow. The Lines header exercises wrapping on resize. For intrinsic sizing, Text::measure returns advance and line height in physical pixels before rasterization.

## Background dispatch

Create a Worker in Application::connected using dispatcher.worker(target, closure). Store the worker in your application. Each worker uses one thread and a single pending slot. request replaces queued work, discards old results and signals cancellation to the running task. Check Cancellation::cancelled periodically. The desktop event loop wakes only for a published result. Application::wake receives the target ID if it is still live. Drain each associated worker with take, handle task panics through the returned Result, then return true if the UI changed. Drop workers when their targets go away. Drop cancels outstanding work without blocking the UI thread. Tasks should own their inputs and finish promptly on cancellation. See Lines for an example.

## Windows and services

Application::attached receives a Window handle. Window::open adds a window with its own Ui and Application, open_modal one that blocks its parent. Event::Closed reports when it is gone. All windows share one graphics device and one font cache.

Window::message and Window::pick show message boxes and file dialogs without blocking the application, and answer with Event::Answered and Event::Picked. Window::tray adds an icon to the notification area. These services exist on Windows. Elsewhere they return ServiceError, so offer another way.

Window::open_address opens http, https and mailto addresses in the program of the user and refuses all others.

With the feature images, Image::decode reads PNG, JPEG, GIF and WebP files and scales them down to a given size. Call it on another thread. When the clipboard holds no text, pasting into a text field sends Event::PastedFiles, or Event::PastedImage with that feature.

Window::after and every start timers. Window::request_frame calls Application::frame before the next frame, in step with the display and only while the window is visible. Transition computes eased values from it. Pass durations through SystemPreferences::motion to respect users who switched animations off. Event::Preferences also brings high contrast and the text size of the system.

Return false from Application::close_requested to keep a window with unsaved work open, and a reason from session_ending to ask Windows to wait. save_state is the last chance to store work, also after a panic in a callback.

WindowOptions::renderer selects the GPU with the CPU as reserve (Auto), requires the GPU (Gpu), uses it only while there is much to draw (Adaptive), or stays on the CPU (Cpu), which starts faster and suits small tools. Adaptive suits programs that are open all day. See the measurements at Renderer::Cpu.

## Drawing text

Text::rich_label and Text::rich_paragraph take Span values with colors, weight, slant, lines and a monospaced font. Text::paragraph wraps long text and answers where a caret, a selection or a line is. Keep the returned layout while the text is unchanged.

## Routed activation

Desktop activation follows the same target for pointer release, keyboard and AccessKit. Application::route visits ancestors in capture order, the target, then ancestors in bubble order. Its default calls activate at the target. When overriding route, call activate in Phase::Target to retain that behavior. Return Propagation::Stop to consume an event. Removing, disabling or reparenting the target stops the current route. Embedding hosts can pass Response::activated to Ui::route_activation.

## Drawn content, tables and charts

Ui::set_pieces replaces a control's drawn text with fills and text runs positioned relative to its corner. Colors are theme inks with opacity, so a theme change needs no rebuild. Pieces are clipped to the control. Text pieces end in an ellipsis when they do not fit, accept Align and can highlight byte ranges with Piece::marked. Pieces have no input or accessibility of their own: keep the control's text as a complete accessible name. Labels that do not fit end in an ellipsis. Ui::set_overflow with Overflow::Fit shrinks short values such as a result first.

A table of data with several selected rows, editing and resizable columns starts with set_rows, which takes a key for each row in the order to show, set_mode and show, which fills only cells that are new or out of date. Pass Application::control events to Table::control, keys to Table::key and take changes from next_change. The data-grid template and the datagrid example show all of it.

The older way: Table combines sortable headers, a virtual list, one selected row and a scroll bar. Call layout after a resize, set_count after a model change and draw to fill the visible rows. Forward activations to event, arrow and page keys to step, and wheel, drag and drag_end to scroll, drag and release. Rows are drawn on demand, so a model of millions of rows needs no copies. Rows and scroll bars never take keyboard focus from a click. For other layouts use VirtualList::with_style(Style::Flat) and set pieces for each entry of VirtualList::rows. Recycled rows lose their pieces and kind. A chart can be one control whose pieces are its marks. Hit testing inside it uses Ui::pointer and Ui::bounds.

Ui::set_kind sets the accessible role and state (heading, tab, row, menu item, toggle, progress, scroll bar, image). A selected tab or row in the Flat style is tinted.

## Panels, menus and scroll bars

Ui::panel is a group with a background that stops pointer input from reaching controls behind it. Ui::set_modal limits pointer, keyboard and accessibility actions to one group. Menu uses both for context menus and drop-downs: open it from Application::context or activate, look up activated controls with Menu::index, map arrow keys to Menu::step, and close it from Application::dismiss and on Escape. Menus that are taller than the window scroll. Ui::open_menu does all of this by itself and suits most applications.

Scrollbar draws and hit-tests a thumb. The application owns the offset, passes it to layout, applies the result of Scrollbar::drag in Application::drag and calls release in Application::drag_end.

## Desktop events

Application::hover reports pointer movement without a button. Application::key receives unconsumed keys with Modifiers. Its default calls shortcut. A focused text field keeps editing keys, except Ctrl+C without a selection and Escape without a composition, which reach the application. Application::dropped is called once per dropped path. Ui::copy places text on the clipboard after the callback returns. Dispatcher::wake requests Application::wake from any thread for applications that run their own worker threads. WindowOptions::font prefers an installed family and WindowOptions::icon sets the window icon. Fill the remaining options with ..Default::default() because fields can be added.
