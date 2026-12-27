//! Presentation of a scene through a GPU surface or a CPU buffer.
#[cfg(feature = "hardware")]
use crate::recovery::{Action, Fault, Recovery};
use crate::{Rect, Renderer, Scene};
#[cfg(feature = "hardware")]
use nativyra_render::gpu::{Gpu, Prepared, PresentError, prepare_then};
#[cfg(feature = "hardware")]
use std::{
    cell::{Cell, RefCell},
    rc::Weak,
    sync::{Mutex, PoisonError},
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
    /// Being loaded for the next window that needs one.
    #[cfg(feature = "hardware")]
    prepared: RefCell<Option<Prepared>>,
    /// Windows to draw again once it is loaded.
    #[cfg(feature = "hardware")]
    waiting: Arc<Mutex<Vec<std::sync::Weak<Window>>>>,
    #[cfg(feature = "hardware")]
    last: Cell<u64>,
    #[cfg(feature = "hardware")]
    open: RefCell<Vec<(u64, Weak<RefCell<Gpu>>)>>,
}
impl Devices {
    /// Start loading the driver on another thread if the renderer needs it.
    pub(crate) fn new(renderer: Renderer) -> Self {
        let devices = Self::default();
        #[cfg(feature = "hardware")]
        if matches!(renderer, Renderer::Auto | Renderer::Gpu) {
            devices.prepare();
        }
        #[cfg(not(feature = "hardware"))]
        let _ = renderer;
        devices
    }
}
#[cfg(feature = "hardware")]
impl Devices {
    fn prepare(&self) {
        self.prepared.borrow_mut().get_or_insert_with(|| {
            let waiting = self.waiting.clone();
            prepare_then(move || {
                let mut waiting = waiting.lock().unwrap_or_else(PoisonError::into_inner);
                for window in waiting.drain(..).filter_map(|w| w.upgrade()) {
                    window.request_redraw();
                }
            })
        });
    }
    /// Whether opening would not wait for the driver. If it would, that is
    /// loaded in the background, and the window is drawn again afterwards.
    fn ready(&self, window: &Arc<Window>) -> bool {
        let works = |g: &(u64, Weak<RefCell<Gpu>>)| g.1.strong_count() > 0;
        if self.open.borrow().iter().any(works) {
            return true;
        }
        self.prepare();
        let mut waiting = self.waiting.lock().unwrap_or_else(PoisonError::into_inner);
        // Asked under the lock, so the notification cannot be missed.
        if self.prepared.borrow().as_ref().is_some_and(Prepared::ready) {
            return true;
        }
        let known = |w: &std::sync::Weak<Window>| w.as_ptr() == Arc::as_ptr(window);
        if !waiting.iter().any(known) {
            waiting.push(Arc::downgrade(window));
        }
        false
    }
    /// Draw a window on a device that works, or on a new one.
    fn open(&self, window: &Arc<Window>) -> Result<Hardware> {
        let mut open = self.open.borrow_mut();
        open.retain(|(_, gpu)| gpu.strong_count() > 0);
        let target = target(window)?;
        let shared = open.iter().find_map(|(device, gpu)| {
            // Fails after a loss, until all windows have noticed it.
            let gpu = gpu.upgrade()?;
            let shared = gpu.borrow().share(target.clone()).ok()?;
            Some((*device, shared))
        });
        let (device, gpu) = match shared {
            Some(shared) => shared,
            None => {
                let gpu = match self.prepared.take() {
                    Some(prepared) => Gpu::desktop_prepared(prepared, target.clone())?,
                    None => Gpu::desktop(target.clone())?,
                };
                self.last.set(self.last.get() + 1);
                (self.last.get(), gpu)
            }
        };
        let wake = Arc::downgrade(window);
        gpu.on_device_lost(move || {
            if let Some(window) = wake.upgrade() {
                window.request_redraw();
            }
        });
        let gpu = Rc::new(RefCell::new(gpu));
        open.push((device, Rc::downgrade(&gpu)));
        Ok(Hardware {
            device,
            gpu,
            #[cfg(windows)]
            canvas: target,
        })
    }
    /// No further window may use this device.
    fn retire(&self, device: u64) {
        self.open.borrow_mut().retain(|(d, _)| *d != device);
    }
}
/// What the device draws on. Only on Windows a window cannot go back to the
/// CPU after it.
#[cfg(all(feature = "hardware", windows))]
fn target(window: &Window) -> Result<Arc<nativyra_platform::Canvas>> {
    let parent = crate::view::win32_handle(window).ok_or("no native window")?;
    let canvas = nativyra_platform::Canvas::new(parent, window.inner_size().into());
    Ok(Arc::new(canvas.ok_or("no child window")?))
}
#[cfg(all(feature = "hardware", not(windows)))]
fn target(window: &Arc<Window>) -> Result<Arc<Window>> {
    Ok(window.clone())
}
#[cfg(feature = "hardware")]
struct Hardware {
    device: u64,
    // Fields drop in order, and the canvas has to go last.
    gpu: Rc<RefCell<Gpu>>,
    #[cfg(windows)]
    canvas: Arc<nativyra_platform::Canvas>,
}
#[cfg(feature = "hardware")]
impl Hardware {
    fn present(&self, scene: &Scene) -> std::result::Result<(), PresentError> {
        #[cfg(windows)]
        self.canvas.resize(scene.size().0, scene.size().1);
        self.gpu.borrow_mut().present(scene)
    }
}

enum Backend {
    Offline,
    #[cfg(feature = "hardware")]
    Hardware(Hardware),
    Software(Cpu),
}

/// Decides for `Renderer::Adaptive` who draws.
#[cfg(feature = "hardware")]
#[derive(Default)]
struct Load {
    /// Start of the period and what was drawn since.
    start: Option<Instant>,
    spent: Duration,
    frames: u32,
}
#[cfg(feature = "hardware")]
impl Load {
    /// The CPU gives up after drawing for this part of a period.
    const BUSY: (Duration, Duration) = (Duration::from_millis(100), Duration::from_millis(500));
    /// The GPU is released after a period with at most this many frames, which
    /// leaves room for a caret and a clock.
    const CALM: (u32, Duration) = (20, Duration::from_secs(5));
    /// The CPU drew a frame. Returns whether the GPU should take over.
    fn drawn(&mut self, now: Instant, spent: Duration) -> bool {
        if (self.start).is_none_or(|start| now.duration_since(start) > Self::BUSY.1) {
            self.start = Some(now);
            self.spent = Duration::ZERO;
        }
        self.spent += spent;
        self.spent > Self::BUSY.0
    }
    /// When to ask whether the GPU is still needed.
    fn due(&self) -> Option<Instant> {
        Some(self.start? + Self::CALM.1)
    }
    /// Whether the GPU had little to do.
    fn calm(&mut self, now: Instant) -> bool {
        if self.due().is_none_or(|due| now < due) {
            return false;
        }
        self.start = Some(now);
        std::mem::take(&mut self.frames) <= Self::CALM.0
    }
}

/// Owns the backend of one window and replaces it when it fails.
pub(crate) struct Presenter {
    backend: Backend,
    #[cfg_attr(not(feature = "hardware"), allow(dead_code))]
    devices: Rc<Devices>,
    renderer: Renderer,
    #[cfg(feature = "hardware")]
    recovery: Recovery,
    /// Scene size when the CPU took over from working hardware.
    #[cfg(feature = "hardware")]
    fallback: Option<(u32, u32)>,
    /// The CPU only draws until the GPU is ready.
    #[cfg(feature = "hardware")]
    bridging: bool,
    #[cfg(feature = "hardware")]
    load: Load,
    /// The CPU shall draw the next frame and release the GPU.
    #[cfg(feature = "hardware")]
    leaving: bool,
    #[cfg(feature = "hardware")]
    hidden: Option<Instant>,
}
/// Returning to a window soon should not wait for the GPU.
#[cfg(feature = "hardware")]
const HIDDEN: Duration = Duration::from_secs(5);
impl Presenter {
    pub(crate) fn new(
        #[cfg_attr(not(feature = "hardware"), allow(unused_variables))] window: &Arc<Window>,
        renderer: Renderer,
        devices: &Rc<Devices>,
    ) -> Result<Self> {
        let mut new = Self::offline(renderer, devices.clone());
        if renderer == Renderer::Gpu {
            #[cfg(feature = "hardware")]
            let opened = devices.open(window).map(Backend::Hardware);
            #[cfg(not(feature = "hardware"))]
            let opened: Result<Backend> = Err("built without the gpu feature".into());
            new.backend = opened.map_err(|e| format!("the GPU cannot draw this window: {e}"))?;
        }
        Ok(new)
    }
    fn offline(renderer: Renderer, devices: Rc<Devices>) -> Self {
        Self {
            backend: Backend::Offline,
            devices,
            renderer,
            #[cfg(feature = "hardware")]
            recovery: Recovery::default(),
            #[cfg(feature = "hardware")]
            fallback: None,
            #[cfg(feature = "hardware")]
            bridging: false,
            #[cfg(feature = "hardware")]
            load: Load::default(),
            #[cfg(feature = "hardware")]
            leaving: false,
            #[cfg(feature = "hardware")]
            hidden: None,
        }
    }
    /// Release the surface and start over with the next frame. Windows that
    /// shared a device share the next one as well.
    pub(crate) fn reset(&mut self) {
        #[cfg(feature = "hardware")]
        if let Backend::Hardware(h) = &self.backend {
            self.devices.retire(h.device);
        }
        // Drop the swapchain before attaching another to this window.
        *self = Self::offline(self.renderer, self.devices.clone());
    }
    /// What draws, and its memory for images.
    #[cfg(feature = "inspector")]
    pub(crate) fn facts(&self) -> (&'static str, u64) {
        match &self.backend {
            #[cfg(feature = "hardware")]
            Backend::Hardware(h) => ("GPU", h.gpu.borrow().image_bytes()),
            Backend::Software(_) => ("CPU", 0),
            Backend::Offline => ("-", 0),
        }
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
    /// Give back a GPU that is not needed. Returns whether that takes a frame.
    #[cfg(feature = "hardware")]
    pub(crate) fn tick(&mut self, now: Instant, visible: bool) -> bool {
        // Elsewhere a window keeps the backend it started with.
        let movable = matches!(self.renderer, Renderer::Auto | Renderer::Adaptive);
        let used = matches!(self.backend, Backend::Hardware(_));
        if !used || !movable || !cfg!(windows) {
            self.hidden = None;
            return false;
        }
        if visible {
            self.hidden = None;
            if self.renderer == Renderer::Adaptive && self.load.calm(now) {
                self.leaving = true;
            }
            return self.leaving;
        }
        if now.duration_since(*self.hidden.get_or_insert(now)) >= HIDDEN {
            self.backend = Backend::Offline;
            self.hidden = None;
        }
        false
    }
    #[cfg(not(feature = "hardware"))]
    pub(crate) fn tick(&mut self, _: Instant, _: bool) -> bool {
        false
    }
    /// When to call `tick` again.
    pub(crate) fn deadline(&self) -> Option<Instant> {
        #[cfg(feature = "hardware")]
        if cfg!(windows) && matches!(self.backend, Backend::Hardware(_)) {
            if let Some(hidden) = self.hidden {
                return Some(hidden + HIDDEN);
            }
            if self.renderer == Renderer::Adaptive && !self.leaving {
                return self.load.due();
            }
        }
        None
    }
    /// Show the last frame again, because the system may have lost it. Returns
    /// false if that takes the scene. Hardware always draws, which also finds
    /// a lost device.
    pub(crate) fn repeat(&mut self, window: &Arc<Window>) -> Result<bool> {
        #[cfg(feature = "hardware")]
        if self.bridging && self.devices.ready(window) {
            return Ok(false);
        }
        match &mut self.backend {
            Backend::Software(cpu) => cpu.repeat(window),
            _ => Ok(false),
        }
    }
    /// Choose who draws this frame when nobody does.
    #[cfg(feature = "hardware")]
    fn choose(&mut self, window: &Arc<Window>, scene: &Scene, now: Instant) -> Result<Backend> {
        let hardware = self.renderer != Renderer::Cpu && self.fallback.is_none();
        if hardware && self.renderer != Renderer::Adaptive {
            // Only Windows changes over without a visible gap.
            let wait = self.renderer == Renderer::Gpu || !cfg!(windows);
            if wait || self.devices.ready(window) {
                match self.devices.open(window) {
                    Ok(h) => return Ok(Backend::Hardware(h)),
                    Err(e) => self.unusable(now, scene, &*e),
                }
            } else {
                self.bridging = true;
            }
        }
        Ok(Backend::Software(Cpu::new(window)?))
    }
    #[cfg(feature = "hardware")]
    fn unusable(&mut self, now: Instant, scene: &Scene, e: &dyn std::error::Error) {
        eprintln!("GPU initialization failed, switching to CPU: {e}");
        self.recovery.fall_back(now);
        self.fallback = Some(scene.size());
    }
    /// Show the scene, which changed in the damaged regions. A returned delay means that nothing was drawn and that
    /// the frame should be tried again after it.
    pub(crate) fn present(
        &mut self,
        window: &Arc<Window>,
        scene: &Scene,
        mut damage: Vec<Rect>,
        #[cfg_attr(not(feature = "hardware"), allow(unused_variables))] now: Instant,
    ) -> Result<Option<Duration>> {
        #[cfg(feature = "hardware")]
        {
            if let Some(size) = self.fallback
                && self.recovery.retry(now, size != scene.size())
            {
                self.fallback = None;
                // The CPU goes on until the driver is loaded.
                self.bridging = cfg!(windows) && self.renderer != Renderer::Gpu;
                if !self.bridging {
                    self.backend = Backend::Offline;
                }
            }
            if self.bridging && self.devices.ready(window) {
                self.bridging = false;
                match self.devices.open(window) {
                    // The last picture stays until the first frame covers it.
                    Ok(h) => {
                        self.backend = Backend::Hardware(h);
                        self.load = Load::default();
                    }
                    Err(e) => self.unusable(now, scene, &*e),
                }
            }
            if std::mem::take(&mut self.leaving) {
                // Drawn below the canvas, which goes away afterwards.
                let mut cpu = Cpu::new(window)?;
                cpu.present(window, scene, vec![scene.bounds()])?;
                self.backend = Backend::Software(cpu);
                self.load = Load::default();
                return Ok(None);
            }
        }
        loop {
            match &mut self.backend {
                Backend::Offline => {
                    #[cfg(feature = "hardware")]
                    let next = self.choose(window, scene, now)?;
                    #[cfg(not(feature = "hardware"))]
                    let next = Backend::Software(Cpu::new(window)?);
                    self.backend = next;
                    damage = vec![scene.bounds()];
                }
                #[cfg(feature = "hardware")]
                Backend::Hardware(h) => {
                    window.pre_present_notify();
                    let result = h.present(scene);
                    let Err(error) = result else {
                        self.recovery.presented();
                        self.load.start.get_or_insert(now);
                        self.load.frames += 1;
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
                    #[cfg(feature = "hardware")]
                    let start = Instant::now();
                    cpu.present(window, scene, damage)?;
                    #[cfg(feature = "hardware")]
                    if self.renderer == Renderer::Adaptive
                        && self.fallback.is_none()
                        && !self.bridging
                        && self.load.drawn(now, start.elapsed())
                    {
                        self.bridging = true;
                        // Loads the driver, and the next frame uses it.
                        if self.devices.ready(window) {
                            window.request_redraw();
                        }
                    }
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

#[cfg(all(test, feature = "hardware"))]
mod load_tests {
    use super::*;
    #[test]
    fn the_gpu_is_used_for_much_work_only() {
        let start = Instant::now();
        let ms = Duration::from_millis;
        // A clock, and a small animation at 60 Hz.
        for (every, spent) in [(1000, 20), (16, 1)] {
            let mut load = Load::default();
            let drawn = |i: u64| load.drawn(start + ms(every * i), ms(spent));
            assert!(!(0..500).any(drawn), "{every}");
        }
        let mut load = Load::default();
        let busy = (0..100).position(|i| load.drawn(start + ms(16 * i), ms(5)));
        assert_eq!(busy, Some(20), "after a third of a second");
        // It stays while it has work, and leaves after a period without.
        let mut load = Load {
            start: Some(start),
            frames: 21,
            ..Default::default()
        };
        let due = load.due().unwrap();
        assert!(!load.calm(due - ms(1)) && !load.calm(due));
        load.frames = 20;
        assert!(load.calm(load.due().unwrap()));
    }
}
#[cfg(all(test, windows, feature = "hardware"))]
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
        coming_and_going(&open(300));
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
        let devices = Rc::new(Devices::new(Renderer::Gpu));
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
    /// The CPU draws while the driver loads, and again after a quiet period.
    fn coming_and_going(window: &Arc<Window>) {
        let devices = Rc::new(Devices::new(Renderer::Cpu));
        let scene = Scene::new(300, 300, 0x123456);
        let mut p = Presenter::new(window, Renderer::Adaptive, &devices).unwrap();
        let mut now = Instant::now();
        let mut slowest = Duration::ZERO;
        for round in 0..30 {
            p.present(window, &scene, Vec::new(), now).unwrap();
            assert!(matches!(p.backend, Backend::Software(_)), "round {round}");
            p.bridging = true;
            let limit = Instant::now() + Duration::from_secs(20);
            while !matches!(p.backend, Backend::Hardware(_)) {
                assert!(Instant::now() < limit, "the driver never got ready");
                std::thread::sleep(Duration::from_millis(5));
                p.present(window, &scene, Vec::new(), now).unwrap();
            }
            for _ in 0..3 {
                p.present(window, &scene, Vec::new(), now).unwrap();
            }
            assert!(!p.tick(now, true), "in use");
            now = p.deadline().unwrap();
            let start = Instant::now();
            if round % 2 == 0 {
                assert!(p.tick(now, true), "little was drawn");
                p.present(window, &scene, Vec::new(), now).unwrap();
            } else {
                p.tick(now, false);
                now = p.deadline().unwrap();
                p.tick(now, false);
                assert!(matches!(p.backend, Backend::Offline), "hidden for long");
            }
            slowest = slowest.max(start.elapsed());
            assert_eq!(p.deadline(), None, "nothing to wait for");
        }
        eprintln!("slowest release {slowest:?}");
        assert!(slowest < Duration::from_secs(2), "{slowest:?}");
    }
    fn one_window(window: &Arc<Window>) {
        let scene = Scene::new(128, 128, 0x123456);
        let now = Instant::now();
        let devices = Rc::new(Devices::new(Renderer::Gpu));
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
        for renderer in [Renderer::Cpu, Renderer::Gpu] {
            backend = Presenter::offline(renderer, devices.clone());
            backend.present(window, &scene, Vec::new(), now).unwrap();
            let software = matches!(backend.backend, Backend::Software(_));
            assert_eq!(software, renderer == Renderer::Cpu);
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
