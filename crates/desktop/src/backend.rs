//! Presentation of a scene through a GPU surface or a CPU buffer.
#[cfg(feature = "gpu")]
use crate::recovery::{Action, Fault, Recovery};
use crate::{Rect, Renderer, Scene};
#[cfg(feature = "gpu")]
use nativyra_render::gpu::{Gpu, PresentError};
use std::{
    num::NonZeroU32,
    sync::Arc,
    time::{Duration, Instant},
};
use winit::window::Window;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
type Cpu = softbuffer::Surface<Arc<Window>, Arc<Window>>;
enum Backend {
    Offline,
    #[cfg(feature = "gpu")]
    Hardware(Box<Gpu>),
    Software(Cpu),
}
impl Backend {
    fn open(window: &Arc<Window>, hardware: bool) -> Result<Self> {
        #[cfg(feature = "gpu")]
        if hardware {
            match Self::hardware(window) {
                Ok(backend) => return Ok(backend),
                Err(e) => eprintln!("GPU initialization failed, switching to CPU: {e}"),
            }
        }
        #[cfg(not(feature = "gpu"))]
        let _ = hardware;
        let ctx = softbuffer::Context::new(window.clone())?;
        Ok(Self::Software(softbuffer::Surface::new(
            &ctx,
            window.clone(),
        )?))
    }
    #[cfg(feature = "gpu")]
    fn hardware(window: &Arc<Window>) -> Result<Self> {
        let gpu = Gpu::desktop(window.clone())?;
        let window = Arc::downgrade(window);
        gpu.on_device_lost(move || {
            if let Some(window) = window.upgrade() {
                window.request_redraw();
            }
        });
        Ok(Self::Hardware(Box::new(gpu)))
    }
    #[cfg(not(feature = "gpu"))]
    fn hardware(_: &Arc<Window>) -> Result<Self> {
        Err("built without the gpu feature".into())
    }
}

/// Owns the backend of one window and replaces it when it fails.
pub(crate) struct Presenter {
    backend: Backend,
    hardware: bool,
    #[cfg(feature = "gpu")]
    recovery: Recovery,
    /// Scene size when the CPU took over from working hardware.
    #[cfg(feature = "gpu")]
    fallback: Option<(u32, u32)>,
}
impl Presenter {
    pub(crate) fn new(window: &Arc<Window>, renderer: Renderer) -> Result<Self> {
        let software = renderer == Renderer::Cpu;
        let backend = match renderer {
            Renderer::Gpu => Backend::hardware(window)
                .map_err(|e| format!("the GPU cannot draw this window: {e}"))?,
            _ => Backend::open(window, !software)?,
        };
        Ok(Self {
            backend,
            ..Self::offline(software)
        })
    }
    fn offline(software: bool) -> Self {
        Self {
            backend: Backend::Offline,
            hardware: !software,
            #[cfg(feature = "gpu")]
            recovery: Recovery::default(),
            #[cfg(feature = "gpu")]
            fallback: None,
        }
    }
    /// Release the surface and start over with the next frame.
    pub(crate) fn reset(&mut self) {
        // Drop the swapchain before attaching another to this window.
        *self = Self::offline(!self.hardware);
    }
    /// Presentation waits for the display. The CPU path returns at once.
    pub(crate) fn synchronized(&self) -> bool {
        !matches!(self.backend, Backend::Software(_))
    }
    /// Show the scene. A returned delay means that nothing was drawn and that
    /// the frame should be tried again after it.
    pub(crate) fn present(
        &mut self,
        window: &Arc<Window>,
        scene: &Scene,
        mut damage: Option<Rect>,
        #[cfg_attr(not(feature = "gpu"), allow(unused_variables))] now: Instant,
    ) -> Result<Option<Duration>> {
        #[cfg(feature = "gpu")]
        if let Some(size) = self.fallback
            && self.recovery.retry(now, size != scene.size())
        {
            self.fallback = None;
            self.backend = Backend::Offline;
        }
        loop {
            match &mut self.backend {
                Backend::Offline => {
                    #[cfg(feature = "gpu")]
                    let hardware = self.hardware && self.fallback.is_none();
                    #[cfg(not(feature = "gpu"))]
                    let hardware = self.hardware;
                    self.backend = Backend::open(window, hardware)?;
                    damage = None;
                    #[cfg(feature = "gpu")]
                    if hardware && matches!(self.backend, Backend::Software(_)) {
                        self.recovery.fall_back(now);
                        self.fallback = Some(scene.size());
                    }
                }
                #[cfg(feature = "gpu")]
                Backend::Hardware(gpu) => {
                    window.pre_present_notify();
                    let Err(error) = gpu.present(scene) else {
                        self.recovery.presented();
                        return Ok(None);
                    };
                    let fault = match error {
                        PresentError::Surface(_) => Fault::Surface,
                        PresentError::Limit(_) => Fault::Limit,
                        _ => Fault::DeviceLost,
                    };
                    match self.recovery.fault(now, fault) {
                        Action::Retry(delay) => return Ok(Some(delay)),
                        Action::Rebuild => {
                            eprintln!("GPU presentation failed, trying a fresh device: {error}");
                        }
                        Action::Software => {
                            eprintln!("GPU presentation failed, drawing on the CPU: {error}");
                            self.fallback = Some(scene.size());
                        }
                    }
                    self.backend = Backend::Offline;
                }
                Backend::Software(surface) => {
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
                    return Ok(None);
                }
            }
        }
    }
}

#[cfg(all(test, windows, feature = "gpu"))]
mod tests {
    use super::*;
    use winit::{dpi::LogicalSize, event_loop::EventLoop};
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
        let now = Instant::now();
        let mut backend = Presenter::new(&window, Renderer::Gpu).unwrap();
        backend.present(&window, &scene, None, now).unwrap();
        for _ in 0..3 {
            let Backend::Hardware(gpu) = &backend.backend else {
                panic!("unexpected CPU fallback")
            };
            gpu.destroy_device();
            backend.present(&window, &scene, None, now).unwrap();
            assert!(matches!(backend.backend, Backend::Hardware(_)));
        }
        for software in [true, false] {
            backend = Presenter::offline(software);
            backend.present(&window, &scene, None, now).unwrap();
            assert_eq!(matches!(backend.backend, Backend::Software(_)), software);
        }
        // A scene beyond device limits is drawn on the CPU, and hardware
        // returns once the cause is gone.
        let huge = Scene::new(70_000, 1, 0x123456);
        let soon = now + Duration::from_secs(1);
        let later = now + Duration::from_secs(5);
        for (scene, now, software) in [
            (&huge, now, true),
            (&scene, soon, true),
            (&scene, later, false),
        ] {
            assert_eq!(backend.present(&window, scene, None, now).unwrap(), None);
            assert_eq!(matches!(backend.backend, Backend::Software(_)), software);
        }
    }
}
