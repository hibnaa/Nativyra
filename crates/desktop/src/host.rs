use super::*;
use accesskit_winit::{Adapter, Event, WindowEvent as AccessEvent};
use nativyra_core::Frames;
use std::{error::Error, num::NonZeroU32, sync::Arc};
use winit::{
    application::ApplicationHandler,
    dpi::LogicalSize,
    event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy},
    window::{CursorIcon, Window, WindowId},
};

type Result<T> = std::result::Result<T, Box<dyn Error>>;
type Cpu = softbuffer::Surface<Arc<Window>, Arc<Window>>;
enum Backend {
    #[cfg(feature = "gpu")]
    Hardware(Box<nativyra_render::gpu::Gpu>),
    Software(Cpu),
}

impl Backend {
    fn new(window: &Arc<Window>, software: bool) -> Result<Self> {
        #[cfg(feature = "gpu")]
        if !software {
            match nativyra_render::gpu::Gpu::desktop(window.clone()) {
                Ok(gpu) => return Ok(Self::Hardware(Box::new(gpu))),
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
        window.pre_present_notify();
        match self {
            #[cfg(feature = "gpu")]
            Self::Hardware(gpu) => {
                if let Err(e) = gpu.present(scene) {
                    eprintln!("GPU presentation failed, switching to CPU: {e}");
                    *self = Self::new(window, true)?;
                    return self.present(window, scene, None);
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
                buffer.present()?;
            }
        }
        Ok(())
    }
}
struct Native {
    adapter: Adapter,
    backend: Backend,
    window: Arc<Window>,
}
struct Host<A> {
    native: Option<Native>,
    proxy: EventLoopProxy<Event>,
    frames: Frames,
    shift: bool,
    pointer: Option<(f32, f32)>,
    app: A,
    ui: Ui,
    text: Text,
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
            .with_min_inner_size(LogicalSize::new(o.minimum.0, o.minimum.1));
        let window = Arc::new(events.create_window(attributes)?);
        let adapter = Adapter::with_event_loop_proxy(events, &window, self.proxy.clone());
        let backend = Backend::new(&window, o.software)?;
        self.native = Some(Native {
            adapter,
            backend,
            window: window.clone(),
        });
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
    fn dispatch(&mut self, response: Response) {
        if let Some(id) = response.activated {
            self.app.activate(&mut self.ui, id)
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
    fn draw(&mut self) -> Result<()> {
        let (Some(v), Some(n)) = (self.frames.begin(), self.native.as_mut()) else {
            return Ok(());
        };
        let scene = self.ui.scene(v, &mut self.text);
        n.backend
            .present(&n.window, &scene, self.ui.take_damage(v))?;
        n.adapter
            .update_if_active(|| self.ui.semantics(v, &self.options.title));
        Ok(())
    }
}

impl<A: Application> ApplicationHandler<Event> for Host<A> {
    fn resumed(&mut self, events: &ActiveEventLoop) {
        if self.native.is_none()
            && let Err(e) = self.open(events)
        {
            self.error = Some(e);
            events.exit()
        }
    }
    fn suspended(&mut self, _: &ActiveEventLoop) {
        self.frames.resize(None);
        self.native = None;
        self.shift = false;
    }
    fn user_event(&mut self, _: &ActiveEventLoop, event: Event) {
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
                let response = self.ui.access(a.target_node, a.action);
                self.dispatch(response);
            }
            AccessEvent::AccessibilityDeactivated => {}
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
                self.shift = false;
                self.pointer = None;
                self.input(Input::Cancel)
            }
            WindowEvent::CursorMoved { position, .. } => {
                if let Some(v) = self.frames.viewport() {
                    let (x, y) = v.logical(position.x as f32, position.y as f32);
                    self.pointer = Some((x, y));
                    let response = self.ui.input(Input::Move(x, y));
                    if response.changed {
                        n.window.set_cursor(if self.ui.hovered().is_some() {
                            CursorIcon::Pointer
                        } else {
                            CursorIcon::Default
                        })
                    }
                    self.dispatch(response)
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let dy = match delta {
                    MouseScrollDelta::LineDelta(_, y) => -f64::from(y) * 40.,
                    MouseScrollDelta::PixelDelta(p) => -p.y / n.window.scale_factor(),
                };
                if dy.is_finite() && dy != 0. && self.app.scroll(&mut self.ui, dy) {
                    self.dispatch(Response {
                        changed: true,
                        activated: None,
                    });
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
            } => self.input(if state.is_pressed() {
                Input::Down
            } else {
                Input::Up
            }),
            WindowEvent::ModifiersChanged(m) => self.shift = m.state().shift_key(),
            WindowEvent::KeyboardInput {
                event,
                is_synthetic: false,
                ..
            } if event.state == ElementState::Pressed => match event.logical_key {
                Key::Named(NamedKey::Tab) => self.input(Input::Tab {
                    reverse: self.shift,
                }),
                Key::Named(NamedKey::Space) if !event.repeat => self.input(Input::Activate),
                key => {
                    if self.app.shortcut(&mut self.ui, &key) {
                        self.dispatch(Response {
                            changed: true,
                            activated: None,
                        })
                    } else if key == Key::Named(NamedKey::Enter) && !event.repeat {
                        self.input(Input::Activate)
                    }
                }
            },
            _ => {}
        }
    }
}

/// Run a single desktop window on the process main thread.
pub fn run(options: WindowOptions, ui: Ui, app: impl Application) -> Result<()> {
    let events = EventLoop::<Event>::with_user_event().build()?;
    events.set_control_flow(ControlFlow::Wait);
    let mut host = Host {
        native: None,
        proxy: events.create_proxy(),
        frames: Frames::default(),
        shift: false,
        pointer: None,
        app,
        ui,
        text: Text::default(),
        options,
        error: None,
    };
    events.run_app(&mut host)?;
    if let Some(e) = host.error {
        return Err(e);
    }
    Ok(())
}
