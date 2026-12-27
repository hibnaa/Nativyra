//! Presentation of a scene through a GPU surface or a CPU buffer.
use crate::{Rect, Scene};
use std::{num::NonZeroU32, sync::Arc};
use winit::window::Window;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
type Cpu = softbuffer::Surface<Arc<Window>, Arc<Window>>;
pub(crate) enum Backend {
    Offline {
        software: bool,
    },
    #[cfg(feature = "gpu")]
    Hardware(Box<nativyra_render::gpu::Gpu>),
    Software(Cpu),
}

impl Backend {
    pub(crate) fn new(window: &Arc<Window>, software: bool) -> Result<Self> {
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
    pub(crate) fn present(
        &mut self,
        window: &Arc<Window>,
        scene: &Scene,
        damage: Option<Rect>,
    ) -> Result<()> {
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
}
