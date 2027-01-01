//! State and event handling of one native window.
use crate::{
    Application, Axis, Cursor, Dispatcher, Edit, Event, FrameTime, Id, Input, Key, Modifiers,
    NamedKey, Press, Response, SystemPreferences, Text, Ui, Viewport, Window as Handle,
    WindowOptions,
    backend::Presenter,
    caret::{Blink, Caret},
    clipboard::{Clipboard, copy_selection},
    editing::{Action, Clicks, Limits, plain},
    host::{Result, Shared},
    touch::{Contact, Step, Touch},
    wheel::{Notch, sideways},
    window::{Post, show},
};
use accesskit_winit::{Adapter, WindowEvent as AccessEvent};
use nativyra_core::Frames;
use std::{
    cell::LazyCell,
    sync::Arc,
    time::{Duration, Instant},
};
use winit::{
    dpi::{LogicalPosition, LogicalSize, PhysicalPosition},
    event::{ElementState, Ime, KeyEvent, MouseButton, MouseScrollDelta, TouchPhase, WindowEvent},
    event_loop::ActiveEventLoop,
    window::{CursorIcon, Window, WindowAttributes, WindowId},
};

struct Native {
    adapter: Adapter,
    backend: Presenter,
    #[cfg(windows)]
    watch: Option<nativyra_platform::Watch>,
    window: Arc<Window>,
}
#[cfg(windows)]
pub(crate) fn win32_handle(window: &Window) -> Option<isize> {
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    match window.window_handle().ok()?.as_raw() {
        RawWindowHandle::Win32(handle) => Some(handle.hwnd.get()),
        _ => None,
    }
}
#[cfg(windows)]
fn watch(
    window: &Window,
    proxy: winit::event_loop::EventLoopProxy<crate::host::Message>,
) -> Option<nativyra_platform::Watch> {
    use crate::host::Message;
    let id = window.id();
    nativyra_platform::watch(win32_handle(window)?, move |notice| {
        let _ = proxy.send_event(Message::Notice(id, notice));
    })
}

/// Time between frames of an animation. A synchronized presentation blocks
/// until the display is ready. Half a period only guards against drivers that
/// do not block.
fn frame_period(window: &Window, synchronized: bool) -> Duration {
    let rate = window
        .current_monitor()
        .and_then(|m| m.refresh_rate_millihertz())
        .filter(|&rate| rate >= 1000)
        .unwrap_or(60_000);
    let period = Duration::from_secs(1000) / rate;
    if synchronized { period / 2 } else { period }
}

/// Center over the owner. Windows also keeps an owned window above it.
fn owned_by(mut attributes: WindowAttributes, owner: &Window) -> WindowAttributes {
    #[cfg(windows)]
    {
        use winit::platform::windows::WindowAttributesExtWindows;
        if let Some(handle) = win32_handle(owner) {
            attributes = attributes.with_owner_window(handle);
        }
    }
    if let (Ok(position), Some(size)) = (owner.outer_position(), attributes.inner_size) {
        let outer = owner.outer_size();
        let size = size.to_physical::<u32>(owner.scale_factor());
        let center = |start: i32, outer: u32, inner: u32| {
            start.saturating_add((outer as i32).saturating_sub(inner as i32) / 2)
        };
        attributes = attributes.with_position(PhysicalPosition::new(
            center(position.x, outer.width, size.width),
            center(position.y, outer.height, size.height),
        ));
    }
    attributes
}
/// Place the controls. What moved below the pointer is not the same as before.
fn arrange(ui: &mut Ui, text: &mut Text, v: Viewport, pointer: Option<(f32, f32)>) {
    if ui.layout(text, v)
        && let Some((x, y)) = pointer
    {
        ui.input(Input::Move(x, y));
    }
}
/// Input that a window ignores while a modal one is open.
fn is_input(event: &WindowEvent) -> bool {
    matches!(
        event,
        WindowEvent::CursorMoved { .. }
            | WindowEvent::MouseInput { .. }
            | WindowEvent::MouseWheel { .. }
            | WindowEvent::Touch(_)
            | WindowEvent::KeyboardInput { .. }
            | WindowEvent::Ime(_)
            | WindowEvent::DroppedFile(_)
    )
}

/// Whether drawing would reach the screen. A minimized window has no viewport,
/// so only windows covered by others need this.
#[derive(Default)]
struct Occlusion {
    hidden: bool,
}
impl Occlusion {
    /// Returns true when the window needs one frame to catch up.
    fn set(&mut self, hidden: bool) -> bool {
        std::mem::replace(&mut self.hidden, hidden) && !hidden
    }
}

pub(crate) struct View<'a> {
    native: Option<Native>,
    frames: Frames,
    occlusion: Occlusion,
    modifiers: winit::keyboard::ModifiersState,
    ime_target: Option<Id>,
    dragging: bool,
    pointer: Option<(f32, f32)>,
    touch: Touch,
    clicks: Clicks,
    caret: Caret,
    /// When to select further while the pointer is held outside a text area.
    beyond: Option<Instant>,
    /// The window has the keyboard focus.
    active: bool,
    /// Shape of the pointer that the window has.
    cursor: CursorIcon,
    /// When to repeat a frame that could not be shown.
    retry: Option<Instant>,
    /// Start of the last animated frame while an animation continues.
    animated: Option<Instant>,
    /// Viewport that assistive technology knows. None makes it look again.
    announced: Option<Viewport>,
    /// Shortest time between animated frames.
    period: Duration,
    app: Box<dyn Application + 'a>,
    ui: Ui,
    options: WindowOptions,
    preferences: Option<SystemPreferences>,
    /// `save_state` was called.
    saved: bool,
    #[cfg(feature = "inspector")]
    inspector: crate::inspector::Inspector,
    error: Option<Box<dyn std::error::Error>>,
    handle: Handle,
}

impl<'a> View<'a> {
    pub(crate) fn new(
        handle: Handle,
        options: WindowOptions,
        ui: Ui,
        app: Box<dyn Application + 'a>,
    ) -> Self {
        Self {
            native: None,
            frames: Frames::default(),
            occlusion: Occlusion::default(),
            modifiers: Default::default(),
            ime_target: None,
            dragging: false,
            pointer: None,
            touch: Touch::default(),
            clicks: Clicks::default(),
            caret: Caret::default(),
            beyond: None,
            active: false,
            cursor: CursorIcon::Default,
            retry: None,
            animated: None,
            announced: None,
            period: Duration::ZERO,
            app,
            ui,
            options,
            preferences: None,
            saved: false,
            #[cfg(feature = "inspector")]
            inspector: Default::default(),
            error: None,
            handle,
        }
    }
    /// Prepare the application for the event loop, once.
    pub(crate) fn connect(&mut self, dispatcher: Dispatcher) -> Result<()> {
        self.app.connected(dispatcher)?;
        self.app.attached(&mut self.ui, self.handle.clone());
        Ok(())
    }
    pub(crate) fn id(&self) -> crate::WindowId {
        self.handle.id()
    }
    pub(crate) fn window(&self) -> Option<&Arc<Window>> {
        self.native.as_ref().map(|n| &n.window)
    }
    /// Apply requests to the native window.
    pub(crate) fn apply(&mut self, post: &Post) {
        let Some(n) = &self.native else { return };
        let local = self.handle.local();
        if let Some(title) = local.title.take() {
            n.window.set_title(&title);
            self.options.title = title;
            self.announced = None;
        }
        if local.focus.take() {
            n.window.set_minimized(false);
            n.window.focus_window();
        }
        for request in local.dialogs.take() {
            #[cfg(windows)]
            let owner = win32_handle(&n.window);
            #[cfg(not(windows))]
            let owner = None;
            show(post, self.handle.id(), owner, request);
        }
    }
    pub(crate) fn event(&mut self, event: Event) {
        let changed = self.app.event(&mut self.ui, event);
        self.changed(changed);
    }
    /// Close at the next safe point. Window procedures of the accessibility
    /// adapter and of winit are still running while an event is handled, so
    /// the native window cannot be dropped there.
    pub(crate) fn close(&self) {
        self.handle.local().close.set(true)
    }
    /// Close because of an error. The others go on.
    pub(crate) fn fail(&mut self, error: Box<dyn std::error::Error>) {
        self.error.get_or_insert(error);
        self.close();
    }
    /// The window is about to be dropped. Returns why, if it failed.
    pub(crate) fn closed(&mut self) -> Option<Box<dyn std::error::Error>> {
        self.handle.local().closed.set(true);
        self.error.take()
    }
    pub(crate) fn closing(&self) -> bool {
        self.handle.local().close.get()
    }
    /// Answer a close request made on behalf of the session, if this is one.
    fn session(&mut self) -> bool {
        #[cfg(windows)]
        if let Some(watch) = self.native.as_ref().and_then(|n| n.watch.as_ref())
            && let Some(session) = watch.session()
        {
            match session {
                nativyra_platform::Session::Asked => {
                    let reason = self.app.session_ending(&mut self.ui);
                    watch.answer(reason.as_deref());
                    self.changed(true);
                    return true;
                }
                nativyra_platform::Session::Ending => {
                    self.save_state();
                    self.close();
                    return true;
                }
            }
        }
        false
    }
    fn close_requested(&mut self) {
        if self.app.close_requested(&mut self.ui) {
            return self.close();
        }
        // The application usually answers with a question in the window.
        self.changed(true);
    }
    pub(crate) fn native_id(&self) -> Option<WindowId> {
        self.native.as_ref().map(|n| n.window.id())
    }
    pub(crate) fn owns(&self, id: Id) -> bool {
        self.ui.resolve(id.raw()).is_some()
    }
    /// Write text placed with `Ui::copy`.
    pub(crate) fn copy(&mut self, shared: &mut Shared) {
        if let Some(text) = self.ui.take_copy() {
            shared.clipboard.write(&text);
            self.report_clipboard(shared);
        }
    }
    fn report_clipboard(&mut self, shared: &mut Shared) {
        if let Some(error) = shared.clipboard.take_error() {
            self.event(Event::ClipboardFailed(error));
        }
    }
    pub(crate) fn save_state(&mut self) {
        if !std::mem::replace(&mut self.saved, true) {
            self.app.save_state()
        }
    }
    fn open(
        &mut self,
        events: &ActiveEventLoop,
        shared: &Shared,
        owner: Option<&Window>,
    ) -> Result<()> {
        let o = &self.options;
        let attributes = Window::default_attributes()
            .with_visible(false)
            .with_title(&o.title)
            .with_inner_size(LogicalSize::new(o.size.0, o.size.1))
            .with_min_inner_size(LogicalSize::new(o.minimum.0, o.minimum.1))
            .with_window_icon(o.icon.as_ref().and_then(|(pixels, w, h)| {
                winit::window::Icon::from_rgba(pixels.clone(), *w, *h).ok()
            }));
        let attributes = match owner {
            Some(owner) => owned_by(attributes, owner),
            None => attributes,
        };
        // The CPU draws below the canvas of the GPU before that is removed.
        #[cfg(windows)]
        let attributes = {
            use winit::platform::windows::WindowAttributesExtWindows;
            attributes.with_clip_children(false)
        };
        let window = Arc::new(events.create_window(attributes)?);
        let adapter = Adapter::with_event_loop_proxy(events, &window, shared.proxy.clone());
        let backend = Presenter::new(&window, o.renderer(), &shared.devices)?;
        self.native = Some(Native {
            adapter,
            backend,
            #[cfg(windows)]
            watch: watch(&window, shared.proxy.clone()),
            window: window.clone(),
        });
        if let Some(theme) = window.theme() {
            let dark = theme == winit::window::Theme::Dark;
            self.app.system_theme(&mut self.ui, dark);
        }
        self.refresh_preferences();
        window.set_visible(true);
        self.active |= window.has_focus();
        self.resize();
        Ok(())
    }
    fn refresh_preferences(&mut self) {
        let Some(n) = &self.native else { return };
        let dark = n.window.theme() == Some(winit::window::Theme::Dark);
        let preferences = SystemPreferences::read(dark);
        if self.preferences.replace(preferences) != Some(preferences) {
            self.event(Event::Preferences(preferences));
        }
    }
    fn resize(&mut self) {
        let Some(native) = &mut self.native else {
            return;
        };
        let w = &native.window;
        let size = w.inner_size();
        let v = Viewport::new(size.width, size.height, w.scale_factor() as f32);
        if v == self.frames.viewport() {
            return;
        }
        native.backend.hidden();
        self.pointer = None;
        self.ui.input(Input::Cancel);
        if let Some(v) = v {
            self.app.layout(&mut self.ui, v.bounds())
        }
        if self.frames.resize(v) {
            w.request_redraw()
        }
    }
    /// Redraw after an application callback reported a change.
    fn changed(&mut self, changed: bool) {
        if changed {
            self.dispatch(Response {
                changed,
                ..Default::default()
            });
        }
    }
    fn end_drag(&mut self) {
        if std::mem::take(&mut self.dragging) {
            self.app.drag_end(&mut self.ui);
        }
    }
    fn drag(&mut self) -> bool {
        let (Some(id), Some((x, y))) = (self.ui.pressed(), self.pointer) else {
            return false;
        };
        self.dragging = true;
        !self.ui.dragging_text() && self.app.drag(&mut self.ui, id, x, y)
    }
    fn dispatch(&mut self, mut response: Response) {
        if response.outside {
            response.changed |= self.app.dismiss(&mut self.ui);
        }
        if let Some(id) = response.secondary {
            response.changed |= self.app.context(&mut self.ui, id);
        }
        if let Some(id) = response.activated {
            self.ui
                .route_activation(id, |ui, event| self.app.route(ui, event));
        }
        while let Some(event) = self.ui.next_event() {
            self.app.control(&mut self.ui, event);
            response.changed = true;
        }
        if let Some((x, y)) = self.pointer
            && (response.changed || response.activated.is_some())
        {
            self.ui.input(Input::Move(x, y));
        }
        self.point();
        if response.changed || response.activated.is_some() {
            self.redraw();
        }
    }
    /// Give the pointer the shape for what is below it.
    fn point(&mut self) {
        let Some(n) = self.native.as_ref().filter(|_| self.pointer.is_some()) else {
            return;
        };
        let icon = match (self.ui.resizing(), self.ui.cursor()) {
            (Some(Axis::Horizontal), _) => CursorIcon::EwResize,
            (Some(Axis::Vertical), _) => CursorIcon::NsResize,
            (_, Cursor::Text) => CursorIcon::Text,
            (_, Cursor::Hand) => CursorIcon::Pointer,
            (_, Cursor::Default) => CursorIcon::Default,
        };
        if std::mem::replace(&mut self.cursor, icon) != icon {
            n.window.set_cursor(icon)
        }
    }
    fn input(&mut self, input: Input) {
        let response = self.ui.input(input);
        self.dispatch(response)
    }
    fn pointer_moved(&mut self, shared: &mut Shared, x: f32, y: f32) {
        let Some(v) = self.frames.viewport() else {
            return;
        };
        self.pointer = Some((x, y));
        #[cfg(feature = "inspector")]
        if self.inspector.is_open()
            && let Some(n) = &self.native
        {
            n.window.request_redraw();
        }
        let mut response = self.ui.input(Input::Move(x, y));
        if self.ui.dragging_text() {
            self.ui
                .caret_at(LazyCell::force_mut(&mut shared.text), v, x, true);
            response.changed = true;
        }
        response.changed |= if self.ui.pressed().is_some() {
            self.drag()
        } else {
            self.app.hover(&mut self.ui, x, y)
        };
        self.dispatch(response)
    }
    fn set_modifiers(&mut self, state: winit::keyboard::ModifiersState) {
        self.modifiers = state;
        self.ui.set_modifiers(Modifiers {
            shift: state.shift_key(),
            command: if cfg!(target_os = "macos") {
                state.super_key()
            } else {
                state.control_key()
            },
            alt: state.alt_key(),
        });
    }
    /// Returns whether the pressed control follows the pointer.
    fn press(&mut self, shared: &mut Shared) -> bool {
        self.caret.restart();
        let mut response = self.ui.input(Input::Down);
        let id = if self.ui.dragging_text() {
            self.ui.editing()
        } else {
            self.ui.pressed()
        };
        let clicks = match (id, self.pointer) {
            (Some(id), Some((x, y))) => {
                let limits = Limits::system(self.touch.active());
                self.clicks.press(Instant::now(), x, y, id, limits)
            }
            _ => 1,
        };
        self.ui.set_clicks(clicks);
        // Not for a press elsewhere that leaves the focus in the field.
        if self.ui.dragging_text()
            && let (Some(v), Some((x, _))) = (self.frames.viewport(), self.pointer)
        {
            let text = LazyCell::force_mut(&mut shared.text);
            let extend = self.modifiers.shift_key();
            self.ui.click_at(text, v, x, clicks, extend);
            response.changed = true;
        }
        let dragged = self.drag();
        response.changed |= dragged;
        self.dispatch(response);
        // Sliders and splitters have a value.
        let valued = self
            .ui
            .pressed()
            .is_some_and(|id| self.ui.value(id).is_some());
        // A finger scrolls longer texts instead of selecting.
        let line = self.ui.dragging_text()
            && self.ui.accepts_insertion("")
            && !self.ui.editing().is_some_and(|id| self.ui.is_text_area(id));
        dragged || valued || line
    }
    fn release(&mut self) {
        self.end_drag();
        self.input(Input::Up)
    }
    fn pointer_left(&mut self) {
        self.pointer = None;
        self.input(Input::Leave)
    }
    fn scroll(&mut self, x: f64, y: f64) {
        let mut changed = false;
        if y.is_finite() && y != 0. {
            changed |= self.ui.wheel(y) || self.app.scroll(&mut self.ui, y);
        }
        if x.is_finite() && x != 0. {
            changed |= self.app.scroll_horizontal(&mut self.ui, x);
        }
        self.changed(changed);
    }
    fn touch(&mut self, shared: &mut Shared, steps: [Option<Step>; 3]) {
        for step in steps.into_iter().flatten() {
            match step {
                Step::Move(x, y) => self.pointer_moved(shared, x, y),
                Step::Down => {
                    if self.press(shared) {
                        self.touch.capture();
                    }
                }
                Step::Up => self.release(),
                Step::Cancel => {
                    self.end_drag();
                    // Rows moving below the finger are not hovered.
                    self.pointer = None;
                    self.input(Input::Cancel)
                }
                Step::Leave => self.pointer_left(),
                Step::Scroll(x, y) => self.scroll(x.into(), y.into()),
            }
        }
    }
    /// Run a command of the user in the focused field and report a new value.
    fn edit(&mut self, edit: Edit<'_>) -> bool {
        let Some(id) = self.ui.editing() else {
            return false;
        };
        self.caret.restart();
        let inserting = matches!(edit, Edit::Insert(_));
        let previous = self.ui.text(id).map(str::to_owned);
        let changed = self.ui.edit(edit, self.modifiers.shift_key());
        // Read it now, as the application may edit the field as well.
        let missing = if inserting { self.ui.truncated(id) } else { 0 };
        if changed {
            if self.ui.text(id) != previous.as_deref() {
                self.app.edited(&mut self.ui, id);
            }
            self.changed(true);
        }
        if missing > 0 {
            self.event(Event::Truncated {
                field: id,
                bytes: missing,
            });
        }
        changed
    }
    fn editing_key(&mut self, shared: &mut Shared, event: &KeyEvent) -> bool {
        // Nor while a menu is open, which gets the keys.
        if self.ui.editing().is_none() {
            return false;
        }
        let mac = cfg!(target_os = "macos");
        let lines = self.ui.editing().is_some_and(|id| self.ui.is_text_area(id));
        let Some(action) = Action::new(&event.logical_key, self.modifiers, mac, lines) else {
            return false;
        };
        match action {
            Action::Type => {
                if let Some(text) = event.text.as_deref().filter(|t| !t.is_empty()) {
                    self.edit(Edit::Insert(text));
                }
            }
            // Without a selection the application may copy something else.
            Action::Copy if self.ui.selected_text().is_none_or(str::is_empty) => return false,
            Action::Copy | Action::Cut => {
                let copied = copy_selection(&self.ui, &mut shared.clipboard);
                self.report_clipboard(shared);
                // Nothing may be lost when the clipboard is busy.
                if copied && action == Action::Cut {
                    self.edit(Edit::Delete);
                }
            }
            Action::Paste => {
                let text = shared.clipboard.read();
                self.report_clipboard(shared);
                if let Some(text) = text.filter(|t| !t.is_empty()) {
                    self.edit(Edit::Insert(&text));
                } else if let Some(event) = shared.clipboard.read_other() {
                    self.event(event);
                }
            }
            Action::LineBreak if !self.modifiers.shift_key() && self.ui.submits() => {
                // Holding the key must not send again and again.
                if !event.repeat {
                    self.ui.submit();
                    self.dispatch(Response::default());
                }
            }
            action => {
                let changed = action.edit().is_some_and(|edit| self.edit(edit));
                // Without a composition Escape belongs to the application.
                return changed || action != Action::Cancel;
            }
        }
        true
    }
    pub(crate) fn resume_surface(&mut self) {
        if let Some(n) = &mut self.native {
            n.backend.reset();
            n.window.request_redraw();
            self.pointer = None;
            self.set_modifiers(Default::default());
            self.ui.input(Input::Cancel);
            self.resize();
        }
    }
    fn draw(&mut self, shared: &mut Shared) -> Result<()> {
        let (Some(v), Some(n)) = (self.frames.begin(), self.native.as_mut()) else {
            return Ok(());
        };
        if self.occlusion.hidden {
            // Damage stays in the Ui until the window is visible again.
            return Ok(());
        }
        let now = Instant::now();
        if self.handle.local().frame.replace(false) {
            if self.animated.is_none() {
                self.period = frame_period(&n.window, n.backend.synchronized());
            }
            let delta = self.animated.map_or(Duration::ZERO, |last| now - last);
            if self.app.frame(&mut self.ui, FrameTime { now, delta }) {
                self.handle.local().frame.set(true);
            }
        }
        self.animated = self.handle.local().frame.get().then_some(now);
        let text = LazyCell::force_mut(&mut shared.text);
        arrange(&mut self.ui, text, v, self.pointer);
        // Rows that came into view have to be there in this frame already.
        // Their heights can bring in others, which ends soon.
        for _ in 0..4 {
            if !self.ui.scrolled() {
                break;
            }
            while let Some(event) = self.ui.next_event() {
                self.app.control(&mut self.ui, event);
            }
            arrange(&mut self.ui, text, v, self.pointer);
        }
        let target = self.ui.editing();
        if self.ime_target != target {
            n.window.set_ime_allowed(target.is_some());
            self.ime_target = target;
        }
        if let Some(r) = self.ui.input_bounds() {
            n.window
                .set_ime_cursor_area(LogicalPosition::new(r.x, r.y), LogicalSize::new(r.w, r.h));
        }
        #[cfg(feature = "inspector")]
        let arranged = Instant::now();
        let damage = self.ui.take_damage_rects(v);
        #[cfg(feature = "inspector")]
        let (damage, facts) = if self.inspector.covers() {
            let all = v.bounds().scale(v.scale());
            let area: f32 = damage.iter().map(|r| r.w * r.h).sum();
            let (renderer, atlas) = n.backend.facts();
            let facts = crate::inspector::Facts {
                renderer,
                atlas,
                damage: (area / (all.w * all.h)).abs(),
                regions: damage.len(),
            };
            (vec![all], Some(facts))
        } else {
            (damage, None)
        };
        if damage.is_empty() && n.backend.repeat(&n.window)? {
            self.dispatch(Response::default());
            self.point();
            self.announce(shared);
            return Ok(());
        }
        #[cfg(not(feature = "inspector"))]
        let scene = self.ui.scene(v, text);
        #[cfg(feature = "inspector")]
        let mut scene = self.ui.scene(v, text);
        #[cfg(feature = "inspector")]
        let built = Instant::now();
        #[cfg(feature = "inspector")]
        if self.inspector.is_open()
            && let Some(facts) = &facts
        {
            let pointer = self.pointer;
            self.inspector
                .draw(&mut self.ui, text, &mut scene, v, pointer, facts);
        }
        #[cfg(feature = "inspector")]
        let presenting = Instant::now();
        let delay = n.backend.present(&n.window, &scene, damage, now)?;
        #[cfg(feature = "inspector")]
        self.inspector.record(crate::inspector::Cost {
            layout: arranged - now,
            scene: built - arranged,
            present: presenting.elapsed(),
        });
        self.retry = delay.map(|delay| now + delay);
        // Texts are measured by the layout.
        self.dispatch(Response::default());
        self.point();
        self.announce(shared);
        Ok(())
    }
    /// Tell assistive technology what changed. Names and live regions change
    /// without a frame, and a covered window can still be read.
    pub(crate) fn announce(&mut self, shared: &mut Shared) {
        let (Some(v), Some(n)) = (self.frames.viewport(), &mut self.native) else {
            return;
        };
        let moved = self.announced.replace(v) != Some(v);
        if self.ui.take_semantics_change() || moved {
            let (ui, title) = (&mut self.ui, &self.options.title);
            let pointer = self.pointer;
            n.adapter.update_if_active(|| {
                let text = LazyCell::force_mut(&mut shared.text);
                arrange(ui, text, v, pointer);
                ui.semantics_update(v, title)
                    .unwrap_or_else(|| ui.semantics(v, title))
            });
        }
    }
    /// Create the native window, or renew its surface. A modal window belongs
    /// to its owner.
    pub(crate) fn resumed(
        &mut self,
        events: &ActiveEventLoop,
        shared: &Shared,
        owner: Option<&Window>,
    ) -> Result<()> {
        if self.native.is_none() {
            return self.open(events, shared, owner);
        }
        self.resume_surface();
        Ok(())
    }
    pub(crate) fn suspend(&mut self) {
        self.frames.resize(None);
        self.retry = None;
        self.native = None;
        self.ui.input(Input::Cancel);
        self.ime_target = None;
        self.set_modifiers(Default::default());
    }
    /// Selecting goes on in a text area while the pointer rests outside, which
    /// scrolls it, faster with more distance.
    fn select_beyond(&mut self, now: Instant, shared: &mut Shared) {
        const PAUSE: Duration = Duration::from_millis(50);
        let area = self.ui.pressed().filter(|&id| self.ui.is_text_area(id));
        let bounds = area.and_then(|id| self.ui.bounds(id));
        let (Some(r), Some((x, y)), Some(v)) = (bounds, self.pointer, self.frames.viewport())
        else {
            self.beyond = None;
            return;
        };
        if !self.ui.dragging_text() || (r.y..r.y + r.h).contains(&y) {
            self.beyond = None;
        } else if *self.beyond.get_or_insert(now + PAUSE) <= now {
            self.beyond = Some(now + PAUSE);
            let text = LazyCell::force_mut(&mut shared.text);
            self.ui.caret_at(text, v, x, true);
            self.changed(true);
        }
    }
    /// Let the caret blink while the user can type.
    fn blink(&mut self, now: Instant) {
        let visible = self.visible();
        // Where nothing can be typed it would only keep the process awake.
        let typing = self.ui.accepts_insertion("");
        let shows = if self.active && visible && typing {
            self.caret.shows(now, Blink::system())
        } else {
            self.caret.restart();
            self.active
        };
        if self.ui.set_caret_visible(shows) {
            self.redraw();
        }
    }
    fn redraw(&mut self) {
        if self.frames.invalidate()
            && let Some(n) = &self.native
        {
            n.window.request_redraw();
        }
    }
    /// Deliver timers that elapsed.
    pub(crate) fn timers(&mut self, now: Instant, shared: &mut Shared) {
        loop {
            // The callback may start or cancel timers.
            let due = self.handle.local().schedule.borrow_mut().due(now);
            let Some(timer) = due else { break };
            self.event(Event::Timer(timer));
        }
        // Also passes on events that came up outside of input.
        let changed = self.ui.tick(now);
        self.dispatch(Response {
            changed,
            ..Default::default()
        });
        self.select_beyond(now, shared);
        self.blink(now);
        let visible = self.visible();
        if let Some(n) = &mut self.native
            && n.backend.tick(now, visible)
        {
            self.redraw();
        }
    }
    fn visible(&self) -> bool {
        self.frames.viewport().is_some() && !self.occlusion.hidden
    }
    /// Request a frame that is due and return when to look again.
    pub(crate) fn deadline(&mut self, now: Instant) -> Option<Instant> {
        let visible = self.visible();
        let frame = if !visible {
            None
        } else if self.retry.is_some() {
            self.retry
        } else {
            let animating = self.handle.local().frame.get();
            animating.then(|| self.animated.map_or(now, |last| last + self.period))
        };
        let timer = self.handle.local().schedule.borrow().next();
        let device = self.native.as_ref().and_then(|n| n.backend.deadline());
        let own = [
            timer,
            self.caret.next,
            self.beyond,
            self.ui.deadline(),
            device,
        ];
        let next = own.into_iter().flatten().min();
        let Some(at) = frame else { return next };
        if at > now {
            return next.into_iter().chain([at]).min();
        }
        self.retry = None;
        self.frames.invalidate();
        if let Some(n) = &self.native {
            n.window.request_redraw();
        }
        next
    }
    pub(crate) fn wake(&mut self, target: Id) {
        let changed = self.app.wake(&mut self.ui, target);
        self.changed(changed);
    }
    #[cfg(windows)]
    pub(crate) fn notice(&mut self, shared: &mut Shared, notice: nativyra_platform::Notice) {
        match notice {
            nativyra_platform::Notice::PointerLost(id) => {
                let steps = self.touch.cancel(id.into());
                self.touch(shared, steps)
            }
            nativyra_platform::Notice::Resumed => self.resume_surface(),
            nativyra_platform::Notice::Settings => self.refresh_preferences(),
            // Winit tells this on other systems only.
            nativyra_platform::Notice::Shown(shown) => {
                if self.occlusion.set(!shown)
                    && let Some(n) = &self.native
                {
                    n.window.request_redraw();
                }
            }
        }
    }
    pub(crate) fn access(&mut self, event: AccessEvent, blocked: bool) {
        let Some(n) = &mut self.native else { return };
        match event {
            AccessEvent::InitialTreeRequested => {
                if let Some(v) = self.frames.viewport() {
                    n.adapter
                        .update_if_active(|| self.ui.semantics(v, &self.options.title))
                }
            }
            AccessEvent::ActionRequested(_) if blocked => {}
            AccessEvent::ActionRequested(a) => {
                let access = self.ui.perform(a.action, a.target_node, a.data);
                if let Some(id) = access.edited {
                    self.app.edited(&mut self.ui, id);
                }
                self.dispatch(access.response);
            }
            AccessEvent::AccessibilityDeactivated => {}
        }
    }
    /// A blocked window waits for a modal one. It ignores input.
    pub(crate) fn window_event(
        &mut self,
        shared: &mut Shared,
        event: WindowEvent,
        blocked: bool,
    ) -> Result<()> {
        let Some(n) = self.native.as_mut() else {
            return Ok(());
        };
        n.adapter.process_event(&n.window, &event);
        if matches!(event, WindowEvent::CloseRequested) {
            if !self.session() && !blocked {
                self.close_requested();
            }
            return Ok(());
        }
        if blocked && is_input(&event) {
            return Ok(());
        }
        let Some(n) = &self.native else {
            return Ok(());
        };
        match event {
            WindowEvent::Resized(_) => self.resize(),
            // The matching size only follows. A layout before it would squeeze
            // the view and move scroll positions.
            WindowEvent::ScaleFactorChanged { .. } => n.window.request_redraw(),
            // Perhaps to a display with another refresh rate.
            WindowEvent::Moved(_) if self.animated.is_some() => {
                self.period = frame_period(&n.window, n.backend.synchronized());
            }
            WindowEvent::RedrawRequested => {
                self.resize();
                self.draw(shared)?
            }
            WindowEvent::Occluded(hidden) => {
                if self.occlusion.set(hidden) {
                    n.window.request_redraw();
                }
            }
            // Not every setting is broadcast. The user returns from changing it.
            WindowEvent::Focused(true) => {
                self.active = true;
                self.refresh_preferences()
            }
            WindowEvent::Focused(false) => {
                self.active = false;
                self.set_modifiers(Default::default());
                self.pointer = None;
                self.touch.reset();
                self.end_drag();
                let closed = self.ui.close_popups();
                self.input(Input::Cancel);
                self.changed(closed)
            }
            // Some systems repeat a contact as mouse input.
            WindowEvent::CursorMoved { .. }
            | WindowEvent::CursorLeft { .. }
            | WindowEvent::MouseInput { .. }
                if self.touch.active() => {}
            WindowEvent::CursorMoved { position, .. } => {
                if let Some(v) = self.frames.viewport() {
                    let (x, y) = v.logical(position.x as f32, position.y as f32);
                    self.pointer_moved(shared, x, y);
                }
            }
            WindowEvent::Touch(touch) => {
                let contact = match touch.phase {
                    TouchPhase::Started => Contact::Started,
                    TouchPhase::Moved => Contact::Moved,
                    TouchPhase::Ended => Contact::Ended,
                    TouchPhase::Cancelled => Contact::Cancelled,
                };
                #[cfg(windows)]
                let pen = nativyra_platform::is_pen(touch.id as u32);
                #[cfg(not(windows))]
                let pen = false;
                if let Some(v) = self.frames.viewport() {
                    let (x, y) = v.logical(touch.location.x as f32, touch.location.y as f32);
                    let steps = self.touch.event(contact, touch.id, x, y, pen);
                    self.touch(shared, steps);
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let scroll = match delta {
                    MouseScrollDelta::LineDelta(x, y) => {
                        let page = self.frames.viewport().map_or((0., 0.), |v| {
                            let r = v.bounds();
                            (r.w, r.h)
                        });
                        Notch::system(page).scroll(x, y)
                    }
                    MouseScrollDelta::PixelDelta(p) => {
                        let scale = n.window.scale_factor();
                        (-p.x / scale, -p.y / scale)
                    }
                };
                let (x, y) = sideways(scroll, self.modifiers.shift_key());
                self.scroll(x, y);
            }
            // A selection goes on outside, where the last position counts.
            WindowEvent::CursorLeft { .. } if self.ui.dragging_text() => {}
            WindowEvent::CursorLeft { .. } => self.pointer_left(),
            WindowEvent::MouseInput {
                state,
                button: MouseButton::Left,
                ..
            } => {
                if state.is_pressed() {
                    self.press(shared);
                } else {
                    self.release()
                }
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Right,
                ..
            } => self.input(Input::Secondary),
            WindowEvent::DroppedFile(path) => {
                let changed = self.app.dropped(&mut self.ui, &path);
                self.changed(changed);
            }
            WindowEvent::ThemeChanged(theme) => {
                let dark = theme == winit::window::Theme::Dark;
                let changed = self.app.system_theme(&mut self.ui, dark);
                self.changed(changed);
                self.refresh_preferences();
            }
            WindowEvent::Ime(event)
                if self.ime_target.is_some() && self.ui.editing() == self.ime_target =>
            {
                match event {
                    Ime::Preedit(text, cursor) => {
                        self.edit(Edit::Preedit(&text, cursor.map(|p| p.0)))
                    }
                    Ime::Commit(text) => self.edit(Edit::Insert(&text)),
                    Ime::Disabled => self.edit(Edit::Cancel),
                    Ime::Enabled => false,
                };
            }
            WindowEvent::ModifiersChanged(m) => self.set_modifiers(m.state()),
            WindowEvent::KeyboardInput {
                event,
                is_synthetic: false,
                ..
            } if event.state == ElementState::Pressed => {
                #[cfg(feature = "inspector")]
                if self.modifiers.control_key()
                    && self.modifiers.shift_key()
                    && self.inspector.key(&self.ui, &event.logical_key)
                {
                    if let Some(n) = &self.native {
                        n.window.request_redraw();
                    }
                    return Ok(());
                }
                if self.editing_key(shared, &event) {
                    return Ok(());
                }
                // Holding a key that opened a dialog must not answer it.
                if let Some(key) = plain(&event.logical_key, self.modifiers)
                    && !(event.repeat && matches!(key, Press::Enter | Press::Escape))
                    && let Some(response) = self.ui.key(key)
                {
                    self.dispatch(response);
                    return Ok(());
                }
                match event.logical_key {
                    Key::Named(NamedKey::Tab) => self.input(Input::Tab {
                        reverse: self.modifiers.shift_key(),
                    }),
                    Key::Named(NamedKey::Space) if self.ui.activates() => {
                        if !event.repeat {
                            self.input(Input::Activate)
                        }
                    }
                    key => {
                        let modifiers = self.ui.modifiers();
                        if self.app.key(&mut self.ui, &key, modifiers) {
                            self.changed(true);
                        } else if key == Key::Named(NamedKey::Enter) && !event.repeat {
                            self.input(Input::Activate)
                        }
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn uncovering_draws_once() {
        let mut o = Occlusion::default();
        assert!(!o.set(false), "never covered");
        assert!(!o.set(true) && o.hidden);
        assert!(!o.set(true));
        assert!(o.set(false) && !o.hidden);
        assert!(!o.set(false));
    }
}
