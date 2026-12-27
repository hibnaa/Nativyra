use super::*;
use accesskit_winit::{Adapter, Event as AccessKitEvent, WindowEvent as AccessEvent};
use nativyra_core::Frames;
use std::{error::Error, num::NonZeroU32, sync::Arc};
use winit::{
    application::ApplicationHandler,
    dpi::{LogicalPosition, LogicalSize},
    event::{ElementState, Ime, KeyEvent, MouseButton, MouseScrollDelta, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy},
    window::{CursorIcon, Window, WindowId},
};

enum Event {
    Access(AccessKitEvent),
    Wake(Id),
    #[cfg(target_os = "macos")]
    Power,
    #[cfg(windows)]
    Notice(WindowId, nativyra_platform::Notice),
}
impl From<AccessKitEvent> for Event {
    fn from(value: AccessKitEvent) -> Self {
        Self::Access(value)
    }
}

type Result<T> = std::result::Result<T, Box<dyn Error>>;
type Cpu = softbuffer::Surface<Arc<Window>, Arc<Window>>;
enum Backend {
    Offline {
        software: bool,
    },
    #[cfg(feature = "gpu")]
    Hardware(Box<nativyra_render::gpu::Gpu>),
    Software(Cpu),
}

impl Backend {
    fn new(window: &Arc<Window>, software: bool) -> Result<Self> {
        #[cfg(feature = "gpu")]
        if !software {
            match nativyra_render::gpu::Gpu::desktop(window.clone()) {
                Ok(gpu) => {
                    let window = Arc::downgrade(window);
                    gpu.on_device_lost(move || {
                        if let Some(window) = window.upgrade() {
                            window.request_redraw();
                        }
                    });
                    return Ok(Self::Hardware(Box::new(gpu)));
                }
                Err(e) => eprintln!("GPU initialization failed, switching to CPU: {e}"),
            }
        }
        #[cfg(not(feature = "gpu"))]
        let _ = software;
        let ctx = softbuffer::Context::new(window.clone())?;
        Ok(Self::Software(softbuffer::Surface::new(
            &ctx,
            window.clone(),
        )?))
    }
    fn present(&mut self, window: &Arc<Window>, scene: &Scene, damage: Option<Rect>) -> Result<()> {
        let mut damage = damage;
        #[cfg(feature = "gpu")]
        let mut retried = false;
        loop {
            match self {
                Self::Offline { software } => {
                    *self = Self::new(window, *software)?;
                    damage = None;
                }
                #[cfg(feature = "gpu")]
                Self::Hardware(gpu) => {
                    window.pre_present_notify();
                    match gpu.present(scene) {
                        Ok(()) => return Ok(()),
                        Err(e) => {
                            let next = if retried { "CPU" } else { "a fresh device" };
                            eprintln!("GPU presentation failed, trying {next}: {e}");
                            // Drop the swapchain before attaching another to this window.
                            *self = Self::Offline { software: retried };
                            retried = true;
                        }
                    }
                }
                Self::Software(surface) => {
                    let (w, h) = scene.size();
                    surface.resize(
                        NonZeroU32::new(w).ok_or("empty width")?,
                        NonZeroU32::new(h).ok_or("empty height")?,
                    )?;
                    let mut buffer = surface.buffer_mut()?;
                    let region = if buffer.age() == 1 {
                        damage.unwrap_or(scene.bounds())
                    } else {
                        scene.bounds()
                    };
                    scene.paint(&mut buffer, region)?;
                    window.pre_present_notify();
                    buffer.present()?;
                    return Ok(());
                }
            }
        }
    }
}
struct Native {
    adapter: Adapter,
    backend: Backend,
    #[cfg(windows)]
    _watch: Option<nativyra_platform::Watch>,
    window: Arc<Window>,
}
#[cfg(windows)]
fn watch(window: &Window, proxy: EventLoopProxy<Event>) -> Option<nativyra_platform::Watch> {
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    let RawWindowHandle::Win32(handle) = window.window_handle().ok()?.as_raw() else {
        return None;
    };
    let id = window.id();
    nativyra_platform::watch(handle.hwnd.get(), move |notice| {
        let _ = proxy.send_event(Event::Notice(id, notice));
    })
}
struct Host<A> {
    native: Option<Native>,
    #[cfg(target_os = "macos")]
    power: rightkit_power::Power,
    proxy: EventLoopProxy<Event>,
    frames: Frames,
    modifiers: winit::keyboard::ModifiersState,
    clipboard: Option<arboard::Clipboard>,
    ime_target: Option<Id>,
    dragging: bool,
    pointer: Option<(f32, f32)>,
    app: A,
    ui: Ui,
    text: std::cell::LazyCell<Text, Box<dyn FnOnce() -> Text>>,
    options: WindowOptions,
    error: Option<Box<dyn Error>>,
}

impl<A: Application> Host<A> {
    fn open(&mut self, events: &ActiveEventLoop) -> Result<()> {
        let o = &self.options;
        let attributes = Window::default_attributes()
            .with_visible(false)
            .with_title(&o.title)
            .with_inner_size(LogicalSize::new(o.size.0, o.size.1))
            .with_min_inner_size(LogicalSize::new(o.minimum.0, o.minimum.1))
            .with_window_icon(o.icon.as_ref().and_then(|(pixels, w, h)| {
                winit::window::Icon::from_rgba(pixels.clone(), *w, *h).ok()
            }));
        let window = Arc::new(events.create_window(attributes)?);
        let adapter = Adapter::with_event_loop_proxy(events, &window, self.proxy.clone());
        let backend = Backend::new(&window, o.software)?;
        self.native = Some(Native {
            adapter,
            backend,
            #[cfg(windows)]
            _watch: watch(&window, self.proxy.clone()),
            window: window.clone(),
        });
        if let Some(theme) = window.theme() {
            let dark = theme == winit::window::Theme::Dark;
            self.app.system_theme(&mut self.ui, dark);
        }
        window.set_visible(true);
        self.resize();
        Ok(())
    }
    fn resize(&mut self) {
        let Some(native) = &self.native else { return };
        let w = &native.window;
        let size = w.inner_size();
        let v = Viewport::new(size.width, size.height, w.scale_factor() as f32);
        if v == self.frames.viewport() {
            return;
        }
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
        if let Some((x, y)) = self.pointer
            && (response.changed || response.activated.is_some())
        {
            self.ui.input(Input::Move(x, y));
        }
        if (response.changed || response.activated.is_some())
            && self.frames.invalidate()
            && let Some(n) = &self.native
        {
            n.window.request_redraw();
        }
    }
    fn input(&mut self, input: Input) {
        let response = self.ui.input(input);
        self.dispatch(response)
    }
    fn edit(&mut self, edit: Edit<'_>) {
        let field = self.ui.editing();
        let previous = field.and_then(|id| self.ui.text(id)).map(str::to_owned);
        if self.ui.edit(edit, self.modifiers.shift_key()) {
            if let Some(id) = field
                && self.ui.text(id) != previous.as_deref()
            {
                self.app.edited(&mut self.ui, id);
            }
            self.changed(true);
        }
    }
    fn editing_key(&mut self, event: &KeyEvent) -> bool {
        if self.ui.editing().is_none() {
            return false;
        }
        let command = if cfg!(target_os = "macos") {
            self.modifiers.super_key()
        } else {
            self.modifiers.control_key() && !self.modifiers.alt_key()
        };
        if command {
            let Key::Character(key) = &event.logical_key else {
                return false;
            };
            match key.to_lowercase().as_str() {
                // Without a selection the application may copy something else.
                "c" if self.ui.selected_text().is_none_or(str::is_empty) => return false,
                "a" => self.edit(Edit::SelectAll),
                action @ ("x" | "c" | "v") => {
                    if self.clipboard.is_none() {
                        self.clipboard = arboard::Clipboard::new().ok();
                    }
                    let Some(clipboard) = self.clipboard.as_mut() else {
                        return true;
                    };
                    if clipboard_action(&mut self.ui, clipboard, action) {
                        if let Some(id) = self.ui.editing() {
                            self.app.edited(&mut self.ui, id);
                        }
                        self.changed(true);
                    }
                }
                _ => return false,
            }
            return true;
        }
        match &event.logical_key {
            Key::Named(NamedKey::ArrowLeft) => self.edit(Edit::Left),
            Key::Named(NamedKey::ArrowRight) => self.edit(Edit::Right),
            Key::Named(NamedKey::Home) => self.edit(Edit::Home),
            Key::Named(NamedKey::End) => self.edit(Edit::End),
            Key::Named(NamedKey::Backspace) => self.edit(Edit::Backspace),
            Key::Named(NamedKey::Delete) => self.edit(Edit::Delete),
            Key::Named(NamedKey::Escape) => {
                if !self.ui.edit(Edit::Cancel, false) {
                    return false;
                }
                self.changed(true);
            }
            Key::Character(_) | Key::Named(NamedKey::Space) => {
                if let Some(text) = &event.text
                    && !text.is_empty()
                {
                    self.edit(Edit::Insert(text))
                }
            }
            _ => return false,
        }
        true
    }
    fn resume_surface(&mut self) {
        if let Some(n) = &mut self.native {
            n.backend = Backend::Offline {
                software: self.options.software,
            };
            self.pointer = None;
            self.modifiers = Default::default();
            self.ui.input(Input::Cancel);
            n.window.request_redraw();
            self.resize();
        }
    }
    fn draw(&mut self) -> Result<()> {
        let (Some(v), Some(n)) = (self.frames.begin(), self.native.as_mut()) else {
            return Ok(());
        };
        let target = self.ui.editing();
        if self.ime_target != target {
            n.window.set_ime_allowed(target.is_some());
            self.ime_target = target;
        }
        if let Some(r) = self.ui.input_bounds() {
            n.window
                .set_ime_cursor_area(LogicalPosition::new(r.x, r.y), LogicalSize::new(r.w, r.h));
        }
        let scene = self
            .ui
            .scene(v, std::cell::LazyCell::force_mut(&mut self.text));
        n.backend
            .present(&n.window, &scene, self.ui.take_damage(v))?;
        n.adapter
            .update_if_active(|| self.ui.semantics(v, &self.options.title));
        Ok(())
    }
}

impl<A: Application> ApplicationHandler<Event> for Host<A> {
    fn resumed(&mut self, events: &ActiveEventLoop) {
        if self.native.is_some() {
            self.resume_surface();
        } else if let Err(e) = self.open(events) {
            self.error = Some(e);
            events.exit()
        }
    }
    fn suspended(&mut self, _: &ActiveEventLoop) {
        self.frames.resize(None);
        self.native = None;
        self.ui.input(Input::Cancel);
        self.ime_target = None;
        self.modifiers = Default::default();
    }
    fn user_event(&mut self, _: &ActiveEventLoop, event: Event) {
        let event = match event {
            #[cfg(target_os = "macos")]
            Event::Power => {
                use rightkit_power::Event as PowerEvent;
                for event in self.power.events() {
                    match event {
                        PowerEvent::Suspending(ack) | PowerEvent::EndingSession(ack) => ack.done(),
                        PowerEvent::Resumed => self.resume_surface(),
                        _ => {}
                    }
                }
                return;
            }
            #[cfg(windows)]
            Event::Notice(id, notice) => {
                if self.native.as_ref().is_some_and(|n| n.window.id() == id) {
                    match notice {
                        nativyra_platform::Notice::Resumed => self.resume_surface(),
                    }
                }
                return;
            }
            Event::Access(event) => event,
            Event::Wake(id) => {
                if self.ui.resolve(id.raw()).is_some() && self.app.wake(&mut self.ui, id) {
                    self.changed(true);
                }
                return;
            }
        };
        let Some(n) = self.native.as_mut() else {
            return;
        };
        if event.window_id != n.window.id() {
            return;
        }
        match event.window_event {
            AccessEvent::InitialTreeRequested => {
                if let Some(v) = self.frames.viewport() {
                    n.adapter
                        .update_if_active(|| self.ui.semantics(v, &self.options.title))
                }
            }
            AccessEvent::ActionRequested(a) => {
                if let Some(id) = self.ui.access_value(a.target_node, a.data) {
                    self.app.edited(&mut self.ui, id);
                    self.changed(true);
                } else {
                    let response = self.ui.access(a.target_node, a.action);
                    self.dispatch(response);
                }
            }
            AccessEvent::AccessibilityDeactivated => {}
        }
    }
    fn about_to_wait(&mut self, _: &ActiveEventLoop) {
        if let Some(text) = self.ui.take_copy() {
            if self.clipboard.is_none() {
                self.clipboard = arboard::Clipboard::new().ok();
            }
            if let Some(clipboard) = &mut self.clipboard {
                clipboard.write(&text);
            }
        }
    }
    fn window_event(&mut self, events: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        let Some(n) = self.native.as_mut() else {
            return;
        };
        if id != n.window.id() {
            return;
        }
        n.adapter.process_event(&n.window, &event);
        match event {
            WindowEvent::CloseRequested => events.exit(),
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => self.resize(),
            WindowEvent::RedrawRequested => {
                if let Err(e) = self.draw() {
                    self.error = Some(e);
                    events.exit()
                }
            }
            WindowEvent::Focused(false) => {
                self.modifiers = Default::default();
                self.pointer = None;
                self.end_drag();
                self.input(Input::Cancel)
            }
            WindowEvent::CursorMoved { position, .. } => {
                if let Some(v) = self.frames.viewport() {
                    let (x, y) = v.logical(position.x as f32, position.y as f32);
                    self.pointer = Some((x, y));
                    let mut response = self.ui.input(Input::Move(x, y));
                    if self.ui.dragging_text() {
                        self.ui.caret_at(
                            std::cell::LazyCell::force_mut(&mut self.text),
                            v,
                            x,
                            true,
                        );
                        response.changed = true;
                    }
                    if response.changed {
                        n.window.set_cursor(match self.ui.cursor() {
                            Cursor::Text => CursorIcon::Text,
                            Cursor::Hand => CursorIcon::Pointer,
                            Cursor::Default => CursorIcon::Default,
                        })
                    }
                    response.changed |= if self.ui.pressed().is_some() {
                        self.drag()
                    } else {
                        self.app.hover(&mut self.ui, x, y)
                    };
                    self.dispatch(response)
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let dy = match delta {
                    MouseScrollDelta::LineDelta(_, y) => -f64::from(y) * 40.,
                    MouseScrollDelta::PixelDelta(p) => -p.y / n.window.scale_factor(),
                };
                if dy.is_finite() && dy != 0. && self.app.scroll(&mut self.ui, dy) {
                    self.changed(true);
                }
            }
            WindowEvent::CursorLeft { .. } => {
                self.pointer = None;
                self.input(Input::Leave)
            }
            WindowEvent::MouseInput {
                state,
                button: MouseButton::Left,
                ..
            } => {
                if state.is_pressed() {
                    let mut response = self.ui.input(Input::Down);
                    if self.ui.editing().is_some()
                        && let (Some(v), Some((x, _))) = (self.frames.viewport(), self.pointer)
                    {
                        self.ui.caret_at(
                            std::cell::LazyCell::force_mut(&mut self.text),
                            v,
                            x,
                            self.modifiers.shift_key(),
                        );
                        response.changed = true;
                    }
                    response.changed |= self.drag();
                    self.dispatch(response)
                } else {
                    self.end_drag();
                    self.input(Input::Up)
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
                    Ime::Enabled => {}
                }
            }
            WindowEvent::ModifiersChanged(m) => self.modifiers = m.state(),
            WindowEvent::KeyboardInput {
                event,
                is_synthetic: false,
                ..
            } if event.state == ElementState::Pressed => {
                if self.editing_key(&event) {
                    return;
                }
                match event.logical_key {
                    Key::Named(NamedKey::Tab) => self.input(Input::Tab {
                        reverse: self.modifiers.shift_key(),
                    }),
                    Key::Named(NamedKey::Space) if !event.repeat => self.input(Input::Activate),
                    key => {
                        if self.app.key(
                            &mut self.ui,
                            &key,
                            Modifiers {
                                shift: self.modifiers.shift_key(),
                                command: if cfg!(target_os = "macos") {
                                    self.modifiers.super_key()
                                } else {
                                    self.modifiers.control_key()
                                },
                                alt: self.modifiers.alt_key(),
                            },
                        ) {
                            self.changed(true);
                        } else if key == Key::Named(NamedKey::Enter) && !event.repeat {
                            self.input(Input::Activate)
                        }
                    }
                }
            }
            _ => {}
        }
    }
}

fn load_text(font: Option<String>) -> Text {
    let mut text = Text::default();
    if let Some(name) = font {
        text.set_family(&name);
    }
    text
}
/// Run a single desktop window on the process main thread.
pub fn run(options: WindowOptions, ui: Ui, app: impl Application) -> Result<()> {
    // Overlap system font enumeration with window and device creation.
    let fonts = std::thread::Builder::new()
        .name("nativyra-fonts".into())
        .spawn({
            let font = options.font.clone();
            move || load_text(font)
        });
    let font = options.font.clone();
    let events = EventLoop::<Event>::with_user_event().build()?;
    events.set_control_flow(ControlFlow::Wait);
    let mut host = Host {
        native: None,
        #[cfg(target_os = "macos")]
        power: {
            let proxy = events.create_proxy();
            rightkit_power::Power::spawn(move || {
                let _ = proxy.send_event(Event::Power);
            })
        },
        proxy: events.create_proxy(),
        frames: Frames::default(),
        modifiers: Default::default(),
        clipboard: None,
        ime_target: None,
        dragging: false,
        pointer: None,
        app,
        ui,
        text: std::cell::LazyCell::new(Box::new(move || match fonts {
            Ok(worker) => worker
                .join()
                .unwrap_or_else(|panic| std::panic::resume_unwind(panic)),
            Err(_) => load_text(font),
        })),
        options,
        error: None,
    };
    let proxy = host.proxy.clone();
    host.app.connected(Dispatcher(Arc::new(move |id| {
        proxy.send_event(Event::Wake(id)).is_ok()
    })))?;
    events.run_app(&mut host)?;
    if let Some(e) = host.error {
        return Err(e);
    }
    Ok(())
}

trait Clipboard {
    fn read(&mut self) -> Option<String>;
    fn write(&mut self, text: &str) -> bool;
}
impl Clipboard for arboard::Clipboard {
    fn read(&mut self) -> Option<String> {
        self.get_text().ok()
    }
    fn write(&mut self, text: &str) -> bool {
        self.set_text(text.to_owned()).is_ok()
    }
}
fn clipboard_action(ui: &mut Ui, clipboard: &mut impl Clipboard, action: &str) -> bool {
    if action == "v" {
        return clipboard
            .read()
            .is_some_and(|s| !s.is_empty() && ui.edit(Edit::Insert(&s), false));
    }
    let Some(text) = ui.selected_text() else {
        return false;
    };
    !text.is_empty() && clipboard.write(text) && action == "x" && ui.edit(Edit::Delete, false)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(all(windows, feature = "gpu"))]
    #[test]
    #[ignore = "requires a Windows desktop and hardware GPU"]
    fn hardware_recovery() {
        use winit::platform::windows::EventLoopBuilderExtWindows;
        let events = EventLoop::builder().with_any_thread(true).build().unwrap();
        #[allow(deprecated)]
        let window = Arc::new(
            events
                .create_window(
                    Window::default_attributes()
                        .with_visible(false)
                        .with_inner_size(LogicalSize::new(128, 128)),
                )
                .unwrap(),
        );
        let scene = Scene::new(128, 128, 0x123456);
        let mut backend = Backend::new(&window, false).unwrap();
        backend.present(&window, &scene, None).unwrap();
        for _ in 0..3 {
            let Backend::Hardware(gpu) = &backend else {
                panic!("unexpected CPU fallback")
            };
            gpu.destroy_device();
            backend.present(&window, &scene, None).unwrap();
            assert!(matches!(backend, Backend::Hardware(_)));
        }
        for software in [true, false] {
            backend = Backend::Offline { software };
            backend.present(&window, &scene, None).unwrap();
            assert_eq!(matches!(backend, Backend::Software(_)), software);
        }
    }

    #[test]
    fn cut_requires_successful_copy() {
        struct Local(Option<String>);
        impl Clipboard for Local {
            fn read(&mut self) -> Option<String> {
                self.0.clone()
            }
            fn write(&mut self, text: &str) -> bool {
                let Some(s) = &mut self.0 else { return false };
                text.clone_into(s);
                true
            }
        }
        let mut ui = Ui::default();
        let field = ui.text_input("İşlem").unwrap();
        ui.set_bounds(field, Rect::new(0., 0., 150., 40.));
        ui.input(Input::Focus(field));
        ui.edit(Edit::SelectAll, false);
        assert!(!clipboard_action(&mut ui, &mut Local(None), "x"));
        assert_eq!(ui.text(field), Some("İşlem"));
        let mut clip = Local(Some(String::new()));
        assert!(clipboard_action(&mut ui, &mut clip, "x"));
        assert_eq!(ui.text(field), Some(""));
        assert!(clipboard_action(&mut ui, &mut clip, "v"));
        assert_eq!(ui.text(field), Some("İşlem"));
    }
}
