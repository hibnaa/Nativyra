use super::*;
use crate::{
    backend::Devices, clipboard::SystemClipboard, tree::Tree, view::View, window::Desktop,
};
use accesskit_winit::Event as AccessKitEvent;
use std::{
    cell::LazyCell,
    error::Error,
    panic::{AssertUnwindSafe, catch_unwind, resume_unwind},
    rc::Rc,
    sync::Arc,
    time::Instant,
};
use winit::{
    application::ApplicationHandler,
    event::WindowEvent,
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy},
    window::{Window, WindowId as NativeId},
};

/// Wakes the event loop from other threads.
pub(crate) enum Message {
    Access(AccessKitEvent),
    Wake(Id),
    Post(WindowId, crate::Event),
    #[cfg(target_os = "macos")]
    Power,
    #[cfg(windows)]
    Notice(NativeId, nativyra_platform::Notice),
}
impl From<AccessKitEvent> for Message {
    fn from(value: AccessKitEvent) -> Self {
        Self::Access(value)
    }
}

pub(crate) type Result<T> = std::result::Result<T, Box<dyn Error>>;

/// Resources used by every window of the process.
pub(crate) struct Shared {
    pub(crate) proxy: EventLoopProxy<Message>,
    pub(crate) text: LazyCell<Text, Box<dyn FnOnce() -> Text>>,
    pub(crate) clipboard: SystemClipboard,
    pub(crate) devices: Rc<Devices>,
}
impl Shared {
    fn dispatcher(&self) -> Dispatcher {
        let proxy = self.proxy.clone();
        Dispatcher(Arc::new(move |id| {
            proxy.send_event(Message::Wake(id)).is_ok()
        }))
    }
}

struct Host<'a> {
    /// In opening order, so an owner comes before its modal windows.
    views: Vec<View<'a>>,
    tree: Tree,
    desktop: Rc<Desktop>,
    shared: Shared,
    #[cfg(target_os = "macos")]
    power: rightkit_power::Power,
    error: Option<Box<dyn Error>>,
}
/// Windows itself keeps input from a disabled window and finds the modal one
/// when the user clicks it.
fn set_enabled(window: &Window, enabled: bool) {
    #[cfg(windows)]
    winit::platform::windows::WindowExtWindows::set_enable(window, enabled);
    #[cfg(not(windows))]
    let _ = (window, enabled);
}

impl<'a> Host<'a> {
    fn native(&self, id: NativeId) -> Option<usize> {
        self.views.iter().position(|v| v.native_id() == Some(id))
    }
    fn find(&mut self, id: WindowId) -> Option<&mut View<'a>> {
        self.views.iter_mut().find(|v| v.id() == id)
    }
    fn blocked(&self, index: usize) -> bool {
        self.tree.blocked_by(self.views[index].id()).is_some()
    }
    fn resume(&mut self, events: &ActiveEventLoop, index: usize) {
        let owner = self
            .tree
            .owner(self.views[index].id())
            .and_then(|id| self.find(id)?.window().cloned());
        let view = &mut self.views[index];
        if let Err(e) = view.resumed(events, &self.shared, owner.as_deref()) {
            return view.fail(e);
        }
        if let Some(owner) = owner {
            set_enabled(&owner, false);
        }
    }
    /// Carry out what callbacks asked for. Returns whether further callbacks
    /// ran, which may have asked for more.
    fn requests(&mut self, events: &ActiveEventLoop) -> bool {
        for view in self.views.iter_mut().filter(|v| !v.closing()) {
            view.apply(&self.desktop.post);
        }
        let openings = self.desktop.openings.take();
        let mut called = !openings.is_empty();
        for o in openings {
            let id = o.window.id();
            // A modal window without its owner has nothing left to ask.
            let opener = self.find(o.opener).filter(|v| !v.closing()).is_some();
            if o.modal && !opener {
                o.window.local().closed.set(true);
                continue;
            }
            self.tree.insert(id, opener.then_some(o.opener), o.modal);
            let mut view = View::new(o.window, o.options, o.ui, o.app);
            let connected = view.connect(self.shared.dispatcher());
            self.views.push(view);
            let index = self.views.len() - 1;
            match connected {
                Ok(()) => self.resume(events, index),
                Err(e) => self.views[index].fail(e),
            }
        }
        if self.desktop.quit.take() {
            for view in &self.views {
                view.close();
            }
        }
        let mut closing = Vec::new();
        for view in self.views.iter().filter(|v| v.closing()) {
            for id in self.tree.closing(view.id()) {
                if !closing.contains(&id) {
                    closing.push(id);
                }
            }
        }
        called |= !closing.is_empty();
        // Releasing a graphics device takes a while. Nobody has to watch it.
        let openers: Vec<_> = closing.iter().map(|&id| self.hide(id)).collect();
        for (id, opener) in closing.into_iter().zip(openers) {
            self.remove(id, opener);
        }
        called
    }
    /// Take a window off the screen for good. Returns who opened it.
    fn hide(&mut self, id: WindowId) -> Option<WindowId> {
        let owner = self.tree.owner(id);
        let opener = self.tree.remove(id);
        // Enable the owner first, or Windows activates another application.
        if let Some(owner) = owner
            && self.tree.blocked_by(owner).is_none()
            && let Some(window) = self.find(owner).and_then(|v| v.window())
        {
            set_enabled(window, true);
        }
        if let Some(window) = self.find(id).and_then(|v| v.window()) {
            window.set_visible(false);
        }
        opener
    }
    fn remove(&mut self, id: WindowId, opener: Option<WindowId>) {
        let Some(index) = self.views.iter().position(|v| v.id() == id) else {
            return;
        };
        let mut view = self.views.remove(index);
        let error = view.closed();
        drop(view);
        match opener.and_then(|id| self.find(id)).filter(|v| !v.closing()) {
            Some(opener) => opener.event(crate::Event::Closed {
                window: id,
                error: error.map(|e| e.to_string()),
            }),
            // Nobody is left to hear about it but the caller of `run`.
            None => {
                if let Some(e) = error {
                    self.error.get_or_insert(e);
                }
            }
        }
    }
}

impl ApplicationHandler<Message> for Host<'_> {
    fn resumed(&mut self, events: &ActiveEventLoop) {
        for i in 0..self.views.len() {
            self.resume(events, i);
        }
    }
    fn suspended(&mut self, _: &ActiveEventLoop) {
        for view in &mut self.views {
            view.suspend();
        }
    }
    fn user_event(&mut self, _: &ActiveEventLoop, event: Message) {
        match event {
            #[cfg(target_os = "macos")]
            Message::Power => {
                use rightkit_power::Event as PowerEvent;
                for event in self.power.events() {
                    match event {
                        PowerEvent::Suspending(ack) | PowerEvent::EndingSession(ack) => ack.done(),
                        PowerEvent::Resumed => {
                            for view in &mut self.views {
                                view.resume_surface();
                            }
                        }
                        _ => {}
                    }
                }
            }
            #[cfg(windows)]
            Message::Notice(id, notice) => {
                if let Some(i) = self.native(id) {
                    self.views[i].notice(&mut self.shared, notice);
                }
            }
            Message::Access(event) => {
                if let Some(i) = self.native(event.window_id) {
                    let blocked = self.blocked(i);
                    self.views[i].access(event.window_event, blocked);
                }
            }
            Message::Post(id, event) => {
                if let Some(view) = self.find(id).filter(|v| !v.closing()) {
                    view.event(event);
                }
            }
            Message::Wake(id) => {
                if let Some(view) = self.views.iter_mut().find(|v| v.owns(id)) {
                    view.wake(id);
                }
            }
        }
    }
    fn about_to_wait(&mut self, events: &ActiveEventLoop) {
        let now = Instant::now();
        loop {
            for view in &mut self.views {
                view.timers(now, &mut self.shared);
                view.copy(&mut self.shared);
            }
            if !self.requests(events) {
                break;
            }
        }
        for view in &mut self.views {
            view.announce(&mut self.shared);
        }
        if self.views.is_empty() {
            events.exit()
        }
        let next = self.views.iter_mut().filter_map(|v| v.deadline(now)).min();
        events.set_control_flow(next.map_or(ControlFlow::Wait, ControlFlow::WaitUntil));
    }
    fn window_event(&mut self, _: &ActiveEventLoop, id: NativeId, event: WindowEvent) {
        let Some(i) = self.native(id) else { return };
        if self.views[i].closing() {
            return;
        }
        let top = self.tree.blocked_by(self.views[i].id());
        let pressed = matches!(&event, WindowEvent::MouseInput { state, .. } if state.is_pressed());
        if let Some(top) = top
            && pressed
            && let Some(window) = self.find(top).and_then(|v| v.window())
        {
            window.focus_window();
        }
        let view = &mut self.views[i];
        if let Err(e) = view.window_event(&mut self.shared, event, top.is_some()) {
            view.fail(e);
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
/// Run a desktop application on the process main thread, starting with one
/// window. Returns after the last window closed, with the first failure that no
/// other window was told about.
///
/// # Panics
///
/// A panic in an application callback ends the event loop. The application
/// gets one call of `Application::save_state`, then the panic continues out of
/// this function, so the process fails unless the caller handles it. Nothing
/// is saved with `panic = "abort"`. A program without a console shows nothing
/// by default. Install a hook to keep a record:
///
/// ```no_run
/// std::panic::set_hook(Box::new(|info| {
///     let path = std::env::temp_dir().join("my-app-crash.txt");
///     let _ = std::fs::write(path, info.to_string());
/// }));
/// ```
pub fn run(options: WindowOptions, ui: Ui, app: impl Application) -> Result<()> {
    #[cfg(target_os = "linux")]
    if let Some(problem) = nativyra_platform::missing_library() {
        return Err(problem.into());
    }
    // Overlap system font enumeration with window and device creation.
    let devices = Rc::new(Devices::prepare(options.renderer()));
    let fonts = std::thread::Builder::new()
        .name("nativyra-fonts".into())
        .spawn({
            let font = options.font.clone();
            move || load_text(font)
        });
    let font = options.font.clone();
    let events = EventLoop::<Message>::with_user_event().build()?;
    let proxy = events.create_proxy();
    let desktop = Rc::new(Desktop::new(Arc::new(move |id, event| {
        // The application no longer waits for answers after the loop ended.
        let _ = proxy.send_event(Message::Post(id, event));
    })));
    let window = desktop.window();
    let mut tree = Tree::default();
    tree.insert(window.id(), None, false);
    let mut host = Host {
        views: vec![View::new(window, options, ui, Box::new(app))],
        tree,
        desktop,
        #[cfg(target_os = "macos")]
        power: {
            let proxy = events.create_proxy();
            rightkit_power::Power::spawn(move || {
                let _ = proxy.send_event(Message::Power);
            })
        },
        shared: Shared {
            proxy: events.create_proxy(),
            clipboard: SystemClipboard::default(),
            devices,
            text: LazyCell::new(Box::new(move || match fonts {
                Ok(worker) => worker.join().unwrap_or_else(|panic| resume_unwind(panic)),
                Err(_) => load_text(font),
            })),
        },
        error: None,
    };
    host.views[0].connect(host.shared.dispatcher())?;
    match catch_unwind(AssertUnwindSafe(|| events.run_app(&mut host))) {
        Ok(result) => result?,
        Err(panic) => {
            for view in &mut host.views {
                // Every window gets its chance, whatever the others do.
                let _ = catch_unwind(AssertUnwindSafe(|| view.save_state()));
            }
            resume_unwind(panic);
        }
    }
    match host.error {
        Some(e) => Err(e),
        None => Ok(()),
    }
}
