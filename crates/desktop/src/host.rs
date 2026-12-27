use super::*;
use crate::{clipboard::Clipboard, view::View};
use accesskit_winit::Event as AccessKitEvent;
use std::{cell::LazyCell, error::Error, sync::Arc, time::Instant};
use winit::{
    application::ApplicationHandler,
    event::WindowEvent,
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy},
    window::WindowId,
};

/// Wakes the event loop from other threads.
pub(crate) enum Message {
    Access(AccessKitEvent),
    Wake(Id),
    #[cfg(target_os = "macos")]
    Power,
    #[cfg(windows)]
    Notice(WindowId, nativyra_platform::Notice),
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
    clipboard: Option<arboard::Clipboard>,
}
impl Shared {
    pub(crate) fn clipboard(&mut self) -> Option<&mut arboard::Clipboard> {
        if self.clipboard.is_none() {
            self.clipboard = arboard::Clipboard::new().ok();
        }
        self.clipboard.as_mut()
    }
}

struct Host<'a> {
    views: Vec<View<'a>>,
    shared: Shared,
    #[cfg(target_os = "macos")]
    power: rightkit_power::Power,
    error: Option<Box<dyn Error>>,
}
impl Host<'_> {
    fn view(&mut self, id: WindowId) -> Option<usize> {
        self.views.iter().position(|v| v.native_id() == Some(id))
    }
    fn fail(&mut self, index: usize, error: Box<dyn Error>) {
        self.error.get_or_insert(error);
        self.views[index].close();
    }
}

impl ApplicationHandler<Message> for Host<'_> {
    fn resumed(&mut self, events: &ActiveEventLoop) {
        for i in 0..self.views.len() {
            if let Err(e) = self.views[i].resumed(events, &self.shared) {
                self.fail(i, e);
            }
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
                if let Some(i) = self.view(id) {
                    self.views[i].notice(&mut self.shared, notice);
                }
            }
            Message::Access(event) => {
                if let Some(i) = self.view(event.window_id) {
                    self.views[i].access(event.window_event);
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
        for view in &mut self.views {
            if let Some(text) = view.take_copy()
                && let Some(clipboard) = self.shared.clipboard()
            {
                clipboard.write(&text);
            }
        }
        self.views.retain(|v| !v.closing());
        if self.views.is_empty() {
            events.exit()
        }
        let now = Instant::now();
        let next = self.views.iter_mut().filter_map(|v| v.tick(now)).min();
        events.set_control_flow(next.map_or(ControlFlow::Wait, ControlFlow::WaitUntil));
    }
    fn window_event(&mut self, _: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        let Some(i) = self.view(id) else { return };
        if self.views[i].closing() {
            return;
        }
        if let Err(e) = self.views[i].window_event(&mut self.shared, event) {
            self.fail(i, e);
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
    let events = EventLoop::<Message>::with_user_event().build()?;
    let mut host = Host {
        views: vec![View::new(options, ui, Box::new(app))],
        #[cfg(target_os = "macos")]
        power: {
            let proxy = events.create_proxy();
            rightkit_power::Power::spawn(move || {
                let _ = proxy.send_event(Message::Power);
            })
        },
        shared: Shared {
            proxy: events.create_proxy(),
            clipboard: None,
            text: LazyCell::new(Box::new(move || match fonts {
                Ok(worker) => worker
                    .join()
                    .unwrap_or_else(|panic| std::panic::resume_unwind(panic)),
                Err(_) => load_text(font),
            })),
        },
        error: None,
    };
    let proxy = host.shared.proxy.clone();
    host.views[0]
        .app()
        .connected(Dispatcher(Arc::new(move |id| {
            proxy.send_event(Message::Wake(id)).is_ok()
        })))?;
    host.views[0].attach();
    events.run_app(&mut host)?;
    match host.error {
        Some(e) => Err(e),
        None => Ok(()),
    }
}
