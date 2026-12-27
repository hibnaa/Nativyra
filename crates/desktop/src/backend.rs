//! Presentation of a scene through a GPU surface or a CPU buffer.
#[cfg(feature = "gpu")]
use crate::recovery::{Action, Fault, Recovery};
use crate::{Rect, Renderer, Scene};
#[cfg(feature = "gpu")]
use nativyra_render::gpu::{Gpu, Prepared, PresentError, prepare};
#[cfg(feature = "gpu")]
use std::{
    cell::{Cell, RefCell},
    rc::Weak,
};
use std::{
    collections::VecDeque,
    num::NonZeroU32,
    rc::Rc,
    sync::Arc,
    time::{Duration, Instant},
};
use winit::window::Window;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

/// Pixels of a window in memory.
struct Cpu {
    surface: softbuffer::Surface<Arc<Window>, Arc<Window>>,
    /// Size and regions of the last frames, latest first. The system may hand
    /// out an older buffer that lacks them.
    size: (u32, u32),
    history: VecDeque<Vec<Rect>>,
    /// The system has the last frame, so it only needs the changes.
    kept: bool,
    /// Without a compositor X11 forgets covered parts, and the request to
    /// draw them again can arrive together with changes elsewhere.
    forgets: bool,
}
/// Frames to remember. Systems rotate two or three buffers.
const HISTORY: usize = 3;
impl Cpu {
    fn new(window: &Arc<Window>) -> Result<Self> {
        use winit::raw_window_handle::{HasDisplayHandle, RawDisplayHandle};
        let display = window.display_handle()?.as_raw();
        let ctx = softbuffer::Context::new(window.clone())?;
        Ok(Self {
            surface: softbuffer::Surface::new(&ctx, window.clone())?,
            size: (0, 0),
            history: VecDeque::new(),
            kept: false,
            forgets: matches!(
                display,
                RawDisplayHandle::Xlib(_) | RawDisplayHandle::Xcb(_)
            ),
        })
    }
    fn present(&mut self, window: &Window, scene: &Scene, damage: Vec<Rect>) -> Result<()> {
        let (w, h) = scene.size();
        if self.size != (w, h) {
            self.surface.resize(
                NonZeroU32::new(w).ok_or("empty width")?,
                NonZeroU32::new(h).ok_or("empty height")?,
            )?;
            self.size = (w, h);
            self.history.clear();
            self.kept = false;
        }
        let mut buffer = self.surface.buffer_mut()?;
        let stale = missing(&self.history, buffer.age(), &damage);
        let paint = stale.unwrap_or_else(|| vec![scene.bounds()]);
        for &region in &paint {
            scene.paint(&mut buffer, region)?;
        }
        window.pre_present_notify();
        if self.kept && !damage.is_empty() {
            let regions: Vec<_> = damage.iter().filter_map(|&r| pixels(r, (w, h))).collect();
            buffer.present_with_damage(&regions)?;
        } else {
            buffer.present()?;
        }
        self.kept = !self.forgets;
        self.history.push_front(damage);
        self.history.truncate(HISTORY);
        Ok(())
    }
    fn repeat(&mut self, window: &Window) -> Result<bool> {
        if self.history.is_empty() {
            return Ok(false);
        }
        let buffer = self.surface.buffer_mut()?;
        let current = buffer.age() == 1;
        if current {
            window.pre_present_notify();
            buffer.present()?;
            self.history.push_front(Vec::new());
            self.history.truncate(HISTORY);
        }
        Ok(current)
    }
}
/// Regions in which a buffer differs from the next frame. A buffer of age one
/// holds the last frame. None means that its content is unknown.
fn missing(history: &VecDeque<Vec<Rect>>, age: u8, damage: &[Rect]) -> Option<Vec<Rect>> {
    let since = usize::from(age).checked_sub(1)?;
    // The oldest entry only says what changed after an unknown frame.
    (since < history.len()).then(|| {
        let older = history.iter().take(since).flatten();
        damage.iter().chain(older).copied().collect()
    })
}
/// Whole pixels touched by a region, as `Scene::paint` rounds them.
fn pixels(r: Rect, (w, h): (u32, u32)) -> Option<softbuffer::Rect> {
    let (x, y) = (r.x.max(0.) as u32, r.y.max(0.) as u32);
    let right = ((r.x + r.w).ceil().max(0.) as u32).min(w);
    let bottom = ((r.y + r.h).ceil().max(0.) as u32).min(h);
    Some(softbuffer::Rect {
        x,
        y,
        width: NonZeroU32::new(right.checked_sub(x)?)?,
        height: NonZeroU32::new(bottom.checked_sub(y)?)?,
    })
}

/// Graphics devices in use. Windows share one, because each device costs more
/// than 100 MiB with its driver.
#[derive(Default)]
pub(crate) struct Devices {
    /// Loaded in advance for the first window.
    #[cfg(feature = "gpu")]
    prepared: Cell<Option<Prepared>>,
    #[cfg(feature = "gpu")]
    last: Cell<u64>,
    #[cfg(feature = "gpu")]
    open: RefCell<Vec<(u64, Weak<RefCell<Gpu>>)>>,
}
impl Devices {
    /// Start loading the driver on another thread if the renderer needs it.
    pub(crate) fn prepare(renderer: Renderer) -> Self {
        let devices = Self::default();
        #[cfg(feature = "gpu")]
        if renderer != Renderer::Cpu {
            devices.prepared.set(Some(prepare()));
        }
        #[cfg(not(feature = "gpu"))]
        let _ = renderer;
        devices
    }
}
#[cfg(feature = "gpu")]
impl Devices {
    /// Draw a window on a device that works, or on a new one.
    fn open(&self, window: &Arc<Window>) -> Result<Hardware> {
        let mut open = self.open.borrow_mut();
        open.retain(|(_, gpu)| gpu.strong_count() > 0);
        let shared = open.iter().find_map(|(device, gpu)| {
            // Fails after a loss, until all windows have noticed it.
            let gpu = gpu.upgrade()?;
            let shared = gpu.borrow().share(window.clone()).ok()?;
            Some((*device, shared))
        });
        let (device, gpu) = match shared {
            Some(shared) => shared,
            None => {
                let gpu = match self.prepared.take() {
                    Some(prepared) => Gpu::desktop_prepared(prepared, window.clone())?,
                    None => Gpu::desktop(window.clone())?,
                };
                self.last.set(self.last.get() + 1);
                (self.last.get(), gpu)
            }
        };
        let target = Arc::downgrade(window);
        gpu.on_device_lost(move || {
            if let Some(window) = target.upgrade() {
                window.request_redraw();
            }
        });
        let gpu = Rc::new(RefCell::new(gpu));
        open.push((device, Rc::downgrade(&gpu)));
        Ok(Hardware { device, gpu })
    }
    /// No further window may use this device.
    fn retire(&self, device: u64) {
        self.open.borrow_mut().retain(|(d, _)| *d != device);
    }
}
#[cfg(feature = "gpu")]
struct Hardware {
    device: u64,
    gpu: Rc<RefCell<Gpu>>,
}

enum Backend {
    Offline,
    #[cfg(feature = "gpu")]
    Hardware(Hardware),
    Software(Cpu),
}
impl Backend {
    fn open(window: &Arc<Window>, hardware: bool, devices: &Devices) -> Result<Self> {
        if hardware {
            match Self::hardware(window, devices) {
                Ok(backend) => return Ok(backend),
                #[cfg(feature = "gpu")]
                Err(e) => eprintln!("GPU initialization failed, switching to CPU: {e}"),
                #[cfg(not(feature = "gpu"))]
                Err(_) => {}
            }
        }
        Ok(Self::Software(Cpu::new(window)?))
    }
    #[cfg(feature = "gpu")]
    fn hardware(window: &Arc<Window>, devices: &Devices) -> Result<Self> {
        Ok(Self::Hardware(devices.open(window)?))
    }
    #[cfg(not(feature = "gpu"))]
    fn hardware(_: &Arc<Window>, _: &Devices) -> Result<Self> {
        Err("built without the gpu feature".into())
    }
}

/// Owns the backend of one window and replaces it when it fails.
pub(crate) struct Presenter {
    backend: Backend,
    devices: Rc<Devices>,
    hardware: bool,
    #[cfg(feature = "gpu")]
    recovery: Recovery,
    /// Scene size when the CPU took over from working hardware.
    #[cfg(feature = "gpu")]
    fallback: Option<(u32, u32)>,
}
impl Presenter {
    pub(crate) fn new(
        window: &Arc<Window>,
        renderer: Renderer,
        devices: &Rc<Devices>,
    ) -> Result<Self> {
        let software = renderer == Renderer::Cpu;
        let backend = match renderer {
            Renderer::Gpu => Backend::hardware(window, devices)
                .map_err(|e| format!("the GPU cannot draw this window: {e}"))?,
            _ => Backend::open(window, !software, devices)?,
        };
        Ok(Self {
            backend,
            ..Self::offline(software, devices.clone())
        })
    }
    fn offline(software: bool, devices: Rc<Devices>) -> Self {
        Self {
            backend: Backend::Offline,
            devices,
            hardware: !software,
            #[cfg(feature = "gpu")]
            recovery: Recovery::default(),
            #[cfg(feature = "gpu")]
            fallback: None,
        }
    }
    /// Release the surface and start over with the next frame. Windows that
    /// shared a device share the next one as well.
    pub(crate) fn reset(&mut self) {
        #[cfg(feature = "gpu")]
        if let Backend::Hardware(h) = &self.backend {
            self.devices.retire(h.device);
        }
        // Drop the swapchain before attaching another to this window.
        *self = Self::offline(!self.hardware, self.devices.clone());
    }
    /// Presentation waits for the display. The CPU path returns at once.
    pub(crate) fn synchronized(&self) -> bool {
        !matches!(self.backend, Backend::Software(_))
    }
    /// The window was hidden, and Windows forgets the picture of a minimized
    /// one. The next frame replaces all of it.
    pub(crate) fn hidden(&mut self) {
        if let Backend::Software(cpu) = &mut self.backend {
            cpu.kept = false;
        }
    }
    /// Show the last frame again, because the system may have lost it. Returns
    /// false if that takes the scene. Hardware always draws, which also finds
    /// a lost device.
    pub(crate) fn repeat(&mut self, window: &Window) -> Result<bool> {
        match &mut self.backend {
            Backend::Software(cpu) => cpu.repeat(window),
            _ => Ok(false),
        }
    }
    /// Show the scene, which changed in the damaged regions. A returned delay means that nothing was drawn and that
    /// the frame should be tried again after it.
    pub(crate) fn present(
        &mut self,
        window: &Arc<Window>,
        scene: &Scene,
        mut damage: Vec<Rect>,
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
                    self.backend = Backend::open(window, hardware, &self.devices)?;
                    damage = vec![scene.bounds()];
                    #[cfg(feature = "gpu")]
                    if hardware && matches!(self.backend, Backend::Software(_)) {
                        self.recovery.fall_back(now);
                        self.fallback = Some(scene.size());
                    }
                }
                #[cfg(feature = "gpu")]
                Backend::Hardware(h) => {
                    window.pre_present_notify();
                    let result = h.gpu.borrow_mut().present(scene);
                    let Err(error) = result else {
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
                Backend::Software(cpu) => {
                    cpu.present(window, scene, damage)?;
                    return Ok(None);
                }
            }
        }
    }
}

#[cfg(test)]
mod software_tests {
    use super::*;
    #[test]
    fn older_buffers_catch_up_on_every_frame_since() {
        let r = |x| Rect::new(x, 0., 1., 1.);
        let mut history = VecDeque::new();
        assert_eq!(missing(&history, 1, &[r(1.)]), None, "nothing drawn yet");
        history.push_front(vec![r(0.)]);
        assert_eq!(missing(&history, 0, &[r(1.)]), None, "new buffer");
        assert_eq!(missing(&history, 1, &[r(1.)]), Some(vec![r(1.)]));
        assert_eq!(missing(&history, 2, &[r(1.)]), None, "older than known");
        history.push_front(vec![r(2.), r(3.)]);
        let all = Some(vec![r(1.), r(2.), r(3.)]);
        assert_eq!(missing(&history, 2, &[r(1.)]), all);
        assert_eq!(missing(&history, 1, &[]), Some(vec![]));
    }
    #[test]
    fn presented_regions_cover_painted_pixels() {
        let size = (100, 50);
        let covered = |r| pixels(r, size).map(|p| (p.x, p.y, p.width.get(), p.height.get()));
        assert_eq!(covered(Rect::new(1.5, 2.9, 3., 1.)), Some((1, 2, 4, 2)));
        assert_eq!(covered(Rect::new(-5., -5., 8., 500.)), Some((0, 0, 3, 50)));
        assert_eq!(covered(Rect::new(100., 0., 5., 5.)), None);
        assert_eq!(covered(Rect::new(10., 10., 0., 0.)), None);
    }
}

#[cfg(all(test, windows, feature = "gpu"))]
mod tests {
    use super::*;
    use winit::{dpi::LogicalSize, event_loop::EventLoop};
    /// A process has one event loop, so everything runs in one test.
    #[test]
    #[ignore = "requires a Windows desktop and hardware GPU"]
    fn hardware_recovery() {
        use winit::platform::windows::EventLoopBuilderExtWindows;
        let events = EventLoop::builder().with_any_thread(true).build().unwrap();
        let open = |size: u32| {
            let attributes = Window::default_attributes()
                .with_visible(false)
                .with_inner_size(LogicalSize::new(size, size));
            #[allow(deprecated)]
            Arc::new(events.create_window(attributes).unwrap())
        };
        one_window(&open(128));
        several_windows([64, 200, 333].map(|size| (open(size), size)));
    }
    /// Id of the device that draws the window.
    fn device(p: &Presenter) -> u64 {
        match &p.backend {
            Backend::Hardware(h) => h.device,
            _ => panic!("unexpected CPU fallback"),
        }
    }
    fn several_windows(windows: [(Arc<Window>, u32); 3]) {
        let devices = Rc::new(Devices::prepare(Renderer::Gpu));
        let now = Instant::now();
        let mut open: Vec<_> = windows
            .into_iter()
            .map(|(window, size)| {
                let p = Presenter::new(&window, Renderer::Gpu, &devices).unwrap();
                (p, window, Scene::new(size, size, 0x123456))
            })
            .collect();
        let draw = |open: &mut Vec<(Presenter, Arc<Window>, Scene)>| {
            for _ in 0..3 {
                for (p, window, scene) in open.iter_mut() {
                    p.present(window, scene, Vec::new(), now).unwrap();
                }
            }
            let used: Vec<_> = open.iter().map(|(p, ..)| device(p)).collect();
            assert!(used.iter().all(|&d| d == used[0]), "{used:?}");
            used[0]
        };
        assert_eq!(draw(&mut open), 1);
        // The device outlives the window that created it.
        drop(open.remove(0));
        assert_eq!(draw(&mut open), 1);
        for round in 2..4 {
            let Backend::Hardware(h) = &open[1].0.backend else {
                unreachable!()
            };
            h.gpu.borrow().destroy_device();
            assert_eq!(draw(&mut open), round, "one new device for all");
        }
        // After sleep every window starts over, one by one.
        for (p, window, scene) in &mut open {
            p.reset();
            p.present(window, scene, Vec::new(), now).unwrap();
        }
        assert_eq!(draw(&mut open), 4);
        drop(open);
        devices
            .open
            .borrow_mut()
            .retain(|(_, g)| g.strong_count() > 0);
        assert!(devices.open.borrow().is_empty(), "nothing keeps a device");
    }
    fn one_window(window: &Arc<Window>) {
        let scene = Scene::new(128, 128, 0x123456);
        let now = Instant::now();
        let devices = Rc::new(Devices::prepare(Renderer::Gpu));
        let mut backend = Presenter::new(window, Renderer::Gpu, &devices).unwrap();
        backend.present(window, &scene, Vec::new(), now).unwrap();
        for _ in 0..3 {
            let Backend::Hardware(h) = &backend.backend else {
                panic!("unexpected CPU fallback")
            };
            h.gpu.borrow().destroy_device();
            backend.present(window, &scene, Vec::new(), now).unwrap();
            assert!(matches!(backend.backend, Backend::Hardware(_)));
        }
        for software in [true, false] {
            backend = Presenter::offline(software, devices.clone());
            backend.present(window, &scene, Vec::new(), now).unwrap();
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
            assert_eq!(
                backend.present(window, scene, Vec::new(), now).unwrap(),
                None
            );
            assert_eq!(matches!(backend.backend, Backend::Software(_)), software);
        }
    }
}
