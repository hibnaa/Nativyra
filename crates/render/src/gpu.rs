//! Hardware backend. The same ordered scene remains available for CPU fallback.
use super::{Data, Item, Pixels, Scene, Shape};
use atlas::{AtlasPolicy, PAGES, SIDE, Sheet};
use device::{Core, Status};
use nativyra_core::Rect;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use wgpu::*;

mod atlas;
mod device;

type Result<T> = std::result::Result<T, String>;
/// Raw bits of the rectangle, the clip, four numbers and two words that depend
/// on the shape, the color, the radius, and the shape with its texture. See
/// `scene.wgsl`.
type InstanceData = [u32; 17];

/// Why a frame was not presented. Hosts react differently to each case.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum PresentError {
    /// The device is gone or unusable. Build a new one.
    DeviceLost(String),
    /// The surface was temporarily unavailable. The device is healthy, so
    /// draw again later.
    Surface(String),
    /// The scene is larger than the renderer supports, and a new device would
    /// fail in the same way. Reasons are a surface wider or taller than a
    /// texture may be, more visible image pixels than fit on four atlas pages
    /// of 4096 x 4096 (256 MiB for colors and another 64 MiB for masks such as
    /// text, less if the device limits textures to a smaller size), an atlas the
    /// graphics memory has no room for, or millions of shapes. Later, smaller scenes work again.
    Limit(String),
}
impl std::fmt::Display for PresentError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::DeviceLost(m) => write!(f, "device lost: {m}"),
            Self::Surface(m) => write!(f, "surface unavailable: {m}"),
            Self::Limit(m) => write!(f, "scene exceeds device limits: {m}"),
        }
    }
}
impl std::error::Error for PresentError {}

/// One window on a graphics device. Further windows can use the same device,
/// see [`Gpu::share`].
pub struct Gpu {
    surface: Surface<'static>,
    config: SurfaceConfiguration,
    core: Arc<Core>,
    /// Tells windows on the same device apart.
    view: u64,
    uploaded: u64,
    configured: bool,
    profiling: bool,
}

// The Windows profiler samples a stopped process at each startup boundary.
fn checkpoint(stage: &str, device: Option<&Device>, owned: u64) {
    if std::env::var_os("NATIVYRA_TIME_STARTUP").is_some() {
        eprintln!("NVPROBE,{stage}");
        return;
    }
    let report = device.and_then(Device::generate_allocator_report);
    let (allocated, reserved) = report.map_or((-1, -1), |r| {
        (
            r.total_allocated_bytes as i64,
            r.total_reserved_bytes as i64,
        )
    });
    eprintln!("NVPROBE,{stage},{allocated},{reserved},{owned}");
    let _ = std::io::stdin().read_line(&mut String::new());
}

/// Graphics objects that do not depend on a window, see [`prepare`].
pub struct Prepared {
    core: std::thread::JoinHandle<Result<Core>>,
    done: Arc<AtomicBool>,
}
impl Prepared {
    /// Whether using it would not wait.
    pub fn ready(&self) -> bool {
        self.done.load(Ordering::Acquire)
    }
}

/// Start loading the graphics driver on another thread.
///
/// Creating the instance, the device and the pipeline takes most of the time
/// until a window can show its first frame, and none of it needs the window.
/// Call this at the very start of the program, create the event loop and the
/// window in the meantime, and pass the result to [`Gpu::desktop_prepared`].
/// Dropping the handle instead is fine: the thread ends by itself.
///
/// Like [`Gpu::desktop`] this prefers Vulkan on Windows and follows an
/// explicit `WGPU_BACKEND`.
pub fn prepare() -> Prepared {
    prepare_then(|| ())
}
/// Like [`prepare`], and call a function on that thread as soon as the result
/// is [ready](Prepared::ready), also if it is a failure.
pub fn prepare_then(notify: impl FnOnce() + Send + 'static) -> Prepared {
    let done = Arc::new(AtomicBool::new(false));
    let flag = done.clone();
    let core = std::thread::spawn(move || {
        /// Also notifies after a panic.
        struct Finish<F: FnOnce()>(Arc<AtomicBool>, Option<F>);
        impl<F: FnOnce()> Drop for Finish<F> {
            fn drop(&mut self) {
                self.0.store(true, Ordering::Release);
                if let Some(notify) = self.1.take() {
                    notify()
                }
            }
        }
        let _finish = Finish(flag, Some(notify));
        let load = |backends| {
            let instance = native_instance(backends)?;
            let adapter = select(&instance, None)?;
            // Practically every surface supports this format. If not, only the
            // device and the pipeline are created again.
            Core::new(instance, adapter, TextureFormat::Bgra8Unorm, false)
        };
        match Backends::from_env() {
            Some(backends) => load(backends),
            None if cfg!(windows) => {
                load(Backends::VULKAN).or_else(|_| load(Backends::all() - Backends::VULKAN))
            }
            None => load(Backends::all()),
        }
    });
    Prepared { core, done }
}

fn native_instance(requested: Backends) -> Result<Instance> {
    let backends = requested & Instance::enabled_backend_features();
    if backends.is_empty() {
        return Err("no enabled backend matches WGPU_BACKEND".into());
    }
    Ok(Instance::new(&InstanceDescriptor {
        backends,
        ..Default::default()
    }))
}

impl Gpu {
    pub fn new(window: impl Into<SurfaceTarget<'static>>) -> Result<Self> {
        Self::with_backends(window, Backends::from_env().unwrap_or_else(Backends::all))
    }

    /// Prefer the lower-VRAM Vulkan path on Windows, preserving explicit selection.
    pub fn desktop(window: impl Into<SurfaceTarget<'static>> + Clone) -> Result<Self> {
        if cfg!(windows) && Backends::from_env().is_none() {
            return Self::with_backends(window.clone(), Backends::VULKAN)
                .or_else(|_| Self::with_backends(window, Backends::all() - Backends::VULKAN));
        }
        Self::new(window)
    }

    /// Like [`Gpu::desktop`], with the driver already loaded by [`prepare`].
    /// Waits for it if necessary, and starts over without it if the prepared
    /// device failed or cannot present to this window.
    pub fn desktop_prepared(
        prepared: Prepared,
        window: impl Into<SurfaceTarget<'static>> + Clone,
    ) -> Result<Self> {
        match prepared.core.join() {
            Ok(Ok(core)) => Self::attach(Arc::new(core), window.clone()),
            // Both ways were tried already.
            Ok(Err(e)) if cfg!(windows) => return Err(e),
            _ => Err("preparing the graphics driver failed".into()),
        }
        .or_else(|_| Self::desktop(window))
    }

    /// Open another window on the device of this one.
    ///
    /// Both use the same instance, device, pipeline and image memory, so a
    /// further window costs little more than its swapchain, and images that
    /// one window uploaded are there for the other. Closing windows in any
    /// order is fine, the device is released with the last one.
    ///
    /// Fails if the device is lost or cannot present to the window. Use
    /// [`Gpu::desktop`] in that case. After a loss every window needs a new
    /// `Gpu`: drop the old one, create the first with [`Gpu::desktop`] and
    /// share that with the others.
    pub fn share(&self, window: impl Into<SurfaceTarget<'static>> + Clone) -> Result<Self> {
        Self::attach(self.core.clone(), window)
    }
    fn attach(core: Arc<Core>, window: impl Into<SurfaceTarget<'static>>) -> Result<Self> {
        if core.status.failed() {
            return Err("device lost".into());
        }
        let surface = (core.instance.create_surface(window)).map_err(|e| e.to_string())?;
        if !core.adapter.is_surface_supported(&surface) {
            return Err("adapter cannot present to this window".into());
        }
        if format(&surface, &core.adapter) != Some(core.format) {
            return Err("window needs another pixel format".into());
        }
        Self::assemble(surface, core, false)
    }

    fn with_backends(
        window: impl Into<SurfaceTarget<'static>>,
        backends: Backends,
    ) -> Result<Self> {
        let profiling = cfg!(feature = "startup-probe")
            && std::env::var_os("NATIVYRA_PROFILE_STARTUP").is_some();
        if profiling {
            checkpoint("window", None, 0);
        }
        let instance = native_instance(backends)?;
        if profiling {
            checkpoint("instance", None, 0);
        }
        let surface = instance.create_surface(window).map_err(|e| e.to_string())?;
        let adapter = select(&instance, Some(&surface))?;
        if profiling {
            eprintln!("{:?}", adapter.get_info());
            checkpoint("adapter", None, 0);
        }
        let format = format(&surface, &adapter).ok_or("no compatible unorm surface")?;
        let core = Arc::new(Core::new(instance, adapter, format, profiling)?);
        if profiling {
            checkpoint("pipeline", Some(&core.device), 0);
        }
        Self::assemble(surface, core, profiling)
    }
    fn assemble(surface: Surface<'static>, core: Arc<Core>, profiling: bool) -> Result<Self> {
        let mut config = surface
            .get_default_config(&core.adapter, 1, 1)
            .ok_or("no surface configuration")?;
        config.format = core.format;
        // Frames are short, so queueing a second one gains nothing. It costs a
        // buffer of the size of the window, and DX12 then presents at twice the
        // display rate. Only measured on Windows, others keep their default.
        if cfg!(windows) {
            config.desired_maximum_frame_latency = 1;
        }
        Ok(Self {
            surface,
            config,
            view: core.views.fetch_add(1, Ordering::Relaxed),
            core,
            uploaded: 0,
            configured: false,
            profiling,
        })
    }
    /// Install a wake hook for event loops that sleep between frames, in place
    /// of an earlier one of this window. A lost device calls the hooks of all
    /// windows that use it, each of them once. They may run on a driver thread
    /// and must only enqueue work.
    pub fn on_device_lost(&self, wake: impl Fn() + Send + Sync + 'static) {
        self.core.status.watch(self.view, Box::new(wake));
    }

    /// Explicitly retire this device, for all windows that use it. Subsequent
    /// presentations report loss.
    pub fn destroy_device(&self) {
        self.core.status.fail();
        self.core.device.destroy();
    }

    /// Unpadded atlas bytes queued by the most recent successful frame of this
    /// window.
    pub fn last_image_upload_bytes(&self) -> u64 {
        self.uploaded
    }
    /// Memory for images on the device, which all of its windows share.
    pub fn image_bytes(&self) -> u64 {
        let renderer = self.core.renderer.lock();
        renderer.map_or(0, |r| r.atlas_bytes())
    }
    /// Draw the scene and show it. If the device is lost, every window that
    /// uses it gets [`PresentError::DeviceLost`].
    pub fn present(&mut self, scene: &Scene) -> std::result::Result<(), PresentError> {
        let result = self.present_frame(scene);
        if let Err(PresentError::DeviceLost(_)) = result {
            self.core.status.fail();
        }
        result
    }
    fn present_frame(&mut self, scene: &Scene) -> std::result::Result<(), PresentError> {
        let (width, height) = scene.size();
        let device = &self.core.device;
        if self.core.status.failed() {
            return Err(PresentError::DeviceLost("reported by the driver".into()));
        }
        if width == 0 || height == 0 || width.max(height) > device.limits().max_texture_dimension_2d
        {
            return Err(PresentError::Limit("unsupported surface size".into()));
        }
        if !self.configured || (self.config.width, self.config.height) != (width, height) {
            self.config.width = width;
            self.config.height = height;
            self.surface.configure(device, &self.config);
            self.configured = true;
            if self.profiling {
                checkpoint("surface", Some(device), 0);
            }
        }
        let frame = match self.surface.get_current_texture() {
            Err(SurfaceError::Lost | SurfaceError::Outdated) => {
                self.surface.configure(device, &self.config);
                self.surface.get_current_texture()
            }
            other => other,
        }
        .map_err(|e| match e {
            SurfaceError::OutOfMemory => PresentError::DeviceLost(e.to_string()),
            _ => PresentError::Surface(e.to_string()),
        })?;
        if self.profiling {
            checkpoint("acquire", Some(device), 0);
        }
        let view = frame.texture.create_view(&Default::default());
        {
            // Only drawing needs the lock, waiting for the display does not.
            let mut renderer = (self.core.renderer.lock())
                .map_err(|_| PresentError::DeviceLost("a frame panicked".into()))?;
            renderer.draw(self.view, scene, &view)?;
            self.uploaded = renderer.uploaded;
        }
        if self.profiling {
            checkpoint("submit", Some(device), 0);
        }
        frame.present();
        if self.profiling && std::env::var_os("NATIVYRA_TIME_STARTUP").is_some() {
            checkpoint("present", None, 0);
            self.profiling = false;
        }
        if self.profiling {
            device
                .poll(PollType::wait_indefinitely())
                .map_err(|e| PresentError::DeviceLost(e.to_string()))?;
            let owned = self.core.renderer.lock().map_or(0, |r| {
                r.atlas_bytes() + r.buffer.as_ref().map_or(0, Buffer::size)
            });
            checkpoint("present", Some(device), owned);
            self.profiling = false;
        }
        Ok(())
    }
}

impl Drop for Gpu {
    fn drop(&mut self) {
        self.core.status.forget(self.view);
        if let Ok(mut renderer) = self.core.renderer.lock() {
            renderer.leave(self.view);
        }
    }
}

/// Use the same byte-space compositing convention as the CPU path.
fn format(surface: &Surface<'_>, adapter: &Adapter) -> Option<TextureFormat> {
    let formats = surface.get_capabilities(adapter).formats;
    formats
        .into_iter()
        .find(|f| matches!(f, TextureFormat::Bgra8Unorm | TextureFormat::Rgba8Unorm))
}

fn select(instance: &Instance, surface: Option<&Surface<'_>>) -> Result<Adapter> {
    let a = pollster::block_on(instance.request_adapter(&RequestAdapterOptions {
        power_preference: PowerPreference::LowPower,
        compatible_surface: surface,
        force_fallback_adapter: false,
    }))
    .map_err(|e| e.to_string())?;
    if a.get_info().device_type == DeviceType::Cpu {
        return Err("software adapter".into());
    }
    Ok(a)
}

/// Uploads and replaced pages of at least this size wait for the GPU, so
/// that at most one generation of them is alive besides the current one.
const LARGE: u64 = 4 * 1024 * 1024;

/// Masks and colors live on separate sheets. A scene can bind the pages of
/// both, so the kind of image never splits a draw.
const FORMATS: [TextureFormat; 2] = [TextureFormat::R8Unorm, TextureFormat::Rgba8Unorm];
const TEXTURES: usize = FORMATS.len() * PAGES;
fn kind(image: &Pixels) -> usize {
    match image.data {
        Data::Mask(_) => 0,
        Data::Color(_) => 1,
    }
}
fn texel(format: TextureFormat) -> u32 {
    format.block_copy_size(None).unwrap_or(4)
}
fn bytes(t: &Texture) -> u64 {
    u64::from(t.width()) * u64::from(t.height()) * u64::from(texel(t.format()))
}

/// Draws the scenes of all windows of a device. Buffer writes take effect in
/// the order of submissions, so consecutive frames can share the buffers.
struct Renderer {
    status: Arc<Status>,
    device: Device,
    queue: Queue,
    pipeline: RenderPipeline,
    instances: Vec<InstanceData>,
    buffer: Option<Buffer>,
    buffer_policy: AtlasPolicy,
    /// In the order of [`FORMATS`].
    sheets: [Sheet; 2],
    /// Textures by page id.
    textures: [Vec<(u64, Texture)>; 2],
    group: Option<BindGroup>,
    /// Bound in place of missing pages.
    empty: Texture,
    /// Scene size, the only data shared by all instances.
    uniform: Buffer,
    size: (u32, u32),
    uploaded: u64,
    #[cfg(test)]
    retirement: Option<std::time::Duration>,
    #[cfg(test)]
    throttle: Option<std::time::Duration>,
    vulkan: bool,
    pending: std::collections::VecDeque<SubmissionIndex>,
}

fn instance(item: &Item, clip: Rect, n: [f32; 4], w: [u32; 2], shape: u32) -> InstanceData {
    let [x, y, width, height] = [item.rect.x, item.rect.y, item.rect.w, item.rect.h];
    let [x, y, width, height] = [x, y, width, height].map(f32::to_bits);
    let [cx, cy, cw, ch] = [clip.x, clip.y, clip.w, clip.h].map(f32::to_bits);
    let [n0, n1, n2, n3] = n.map(f32::to_bits);
    let color = u32::from_ne_bytes(item.color);
    let radius = item.radius.to_bits();
    [
        x, y, width, height, cx, cy, cw, ch, n0, n1, n2, n3, w[0], w[1], color, radius, shape,
    ]
}

fn page(device: &Device, format: TextureFormat, width: u32, height: u32) -> Texture {
    device.create_texture(&TextureDescriptor {
        label: Some("image atlas"),
        size: Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: TextureDimension::D2,
        format,
        usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
        view_formats: &[],
    })
}

impl Renderer {
    fn new(adapter: &Adapter, format: TextureFormat, profiling: bool) -> Result<Self> {
        let (device, queue) = pollster::block_on(adapter.request_device(&DeviceDescriptor {
            // Atlas pages get memory of their own, and the rest is tiny. The
            // MemoryUsage preset reserves blocks of 8 MiB for it.
            memory_hints: MemoryHints::Manual {
                suballocated_device_memory_block_size: 1 << 20..4 << 20,
            },
            required_limits: Limits::downlevel_defaults().using_resolution(adapter.limits()),
            ..Default::default()
        }))
        .map_err(|e| e.to_string())?;
        if profiling {
            checkpoint("device", Some(&device), 0);
        }
        let status = Arc::new(Status::default());
        let notify = status.clone();
        device.set_device_lost_callback(move |_, _| notify.fail());
        let notify = status.clone();
        device.on_uncaptured_error(Arc::new(move |e| {
            eprintln!("Nativyra GPU error: {e}");
            notify.fail();
        }));
        device.push_error_scope(ErrorFilter::Validation);
        let shader = device.create_shader_module(include_wgsl!("scene.wgsl"));
        let pipeline=device.create_render_pipeline(&RenderPipelineDescriptor{
            label:Some("Nativyra"),layout:None,
            vertex:VertexState{module:&shader,entry_point:Some("vertex"),compilation_options:Default::default(),
            buffers:&[VertexBufferLayout{array_stride:size_of::<InstanceData>() as u64,step_mode:VertexStepMode::Instance,
            attributes:&vertex_attr_array![0=>Float32x4,1=>Float32x4,2=>Float32x4,3=>Uint32x2,4=>Unorm8x4,5=>Float32,6=>Uint32]}]},
            primitive:Default::default(),depth_stencil:None,multisample:Default::default(),
            fragment:Some(FragmentState{module:&shader,entry_point:Some("fragment"),compilation_options:Default::default(),
            targets:&[Some(ColorTargetState{format,blend:Some(BlendState::ALPHA_BLENDING),write_mask:ColorWrites::ALL})]}),
            multiview:None,cache:None
        });
        if let Some(e) = pollster::block_on(device.pop_error_scope()) {
            return Err(e.to_string());
        }
        let side = device.limits().max_texture_dimension_2d.min(SIDE);
        let empty = page(&device, FORMATS[1], 1, 1);
        let uniform = device.create_buffer(&BufferDescriptor {
            label: None,
            size: 16,
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Ok(Self {
            device,
            queue,
            pipeline,
            status,
            instances: Vec::new(),
            buffer: None,
            buffer_policy: AtlasPolicy::default(),
            pending: Default::default(),
            sheets: [Sheet::new(side), Sheet::new(side)],
            textures: Default::default(),
            group: None,
            empty,
            uniform,
            size: (0, 0),
            uploaded: 0,
            #[cfg(test)]
            retirement: None,
            #[cfg(test)]
            throttle: None,
            vulkan: adapter.get_info().backend == Backend::Vulkan,
        })
    }
    fn failed(&self) -> bool {
        self.status.failed()
    }
    fn leave(&mut self, window: u64) {
        self.sheets.iter_mut().for_each(|s| s.leave(window));
    }
    fn atlas_bytes(&self) -> u64 {
        self.textures.iter().flatten().map(|(_, t)| bytes(t)).sum()
    }
    /// `window` identifies what else shares the atlas.
    fn draw(
        &mut self,
        window: u64,
        scene: &Scene,
        view: &TextureView,
    ) -> std::result::Result<(), PresentError> {
        // Every image of the scene is known before anything is placed, so
        // making room never hits an image that is still needed.
        self.sheets.iter_mut().for_each(|s| s.begin(window));
        for item in &scene.items {
            if let Some(im) = &item.image {
                let sheet = &mut self.sheets[kind(im)];
                for (tile, part) in
                    Sheet::tiles(sheet.side, (im.width, im.height), item.visible(im))
                {
                    sheet.want(im, tile, part);
                }
            }
        }
        for sheet in &mut self.sheets {
            if sheet.commit().is_err() {
                self.reset_atlas();
                let reason = "visible images exceed the atlas budget";
                return Err(PresentError::Limit(reason.into()));
            }
        }
        self.collect(scene);
        let bytes = self.instances.len() as u64 * size_of::<InstanceData>() as u64;
        if bytes > self.device.limits().max_buffer_size.min(1 << 28) {
            self.reset_atlas();
            return Err(PresentError::Limit("too many shapes".into()));
        }
        self.update_atlas()?;
        self.submit(scene, view);
        if self.failed() {
            return Err(PresentError::DeviceLost("lost while drawing".into()));
        }
        Ok(())
    }
    fn reset_atlas(&mut self) {
        self.sheets.iter_mut().for_each(Sheet::clear);
        self.textures = Default::default();
        self.group = None;
    }
    fn collect(&mut self, scene: &Scene) {
        self.instances.clear();
        for item in &scene.items {
            let r = item.rect;
            let Some(im) = &item.image else {
                let mut words = [0; 2];
                let (shape, size) = match item.shape {
                    Shape::Border(width) => (1, width),
                    Shape::Gradient(to, vertical) => {
                        words[0] = u32::from_ne_bytes(to);
                        (2, if vertical { 1. } else { 0. })
                    }
                    Shape::Shadow(blur) => (3, blur),
                    Shape::Line(width) => (4, width),
                    _ => (0, 0.),
                };
                let numbers = [size, 0., 0., 0.];
                self.instances
                    .push(instance(item, item.clip, numbers, words, shape));
                continue;
            };
            let kind = kind(im);
            let sheet = &self.sheets[kind];
            // Scene pixels per image pixel. Tiles meet at the same edges.
            let (sx, sy) = (r.w / im.width as f32, r.h / im.height as f32);
            for (tile, [x, y, w, h]) in
                Sheet::tiles(sheet.side, (im.width, im.height), item.visible(im))
            {
                let (left, top) = (r.x + x as f32 * sx, r.y + y as f32 * sy);
                let right = r.x + (x + w) as f32 * sx;
                let bottom = r.y + (y + h) as f32 * sy;
                let part = Rect::new(left, top, right - left, bottom - top);
                let Some(clip) = item.clip.intersect(part) else {
                    continue;
                };
                let (page, px, py, [tx, ty, tw, th]) = sheet.find(im, tile);
                let numbers = [
                    px as f32 - tx as f32,
                    py as f32 - ty as f32,
                    im.width as f32 / r.w,
                    im.height as f32 / r.h,
                ];
                // Filtering must not reach neighbors on the page.
                let words = [px | py << 16, (px + tw - 1) | (py + th - 1) << 16];
                let shape = if item.shape == Shape::Blit { 5 } else { 6 };
                let texture = ((kind * PAGES + page) as u32) << 8;
                self.instances
                    .push(instance(item, clip, numbers, words, shape | texture));
            }
        }
    }
    /// Bring textures in line with the pages and write new images.
    fn update_atlas(&mut self) -> std::result::Result<(), PresentError> {
        let mut retired = 0;
        self.uploaded = 0;
        for (kind, sheet) in self.sheets.iter().enumerate() {
            self.textures[kind].retain(|(id, t)| {
                let keep = sheet.pages.iter().any(|p| p.id == *id);
                if !keep {
                    retired += bytes(t);
                    self.group = None;
                }
                keep
            });
            let texels = sheet
                .uploads()
                .map(|u| u64::from(u.part[2]) * u64::from(u.part[3]))
                .sum::<u64>();
            self.uploaded += texels * u64::from(texel(FORMATS[kind]));
        }
        // Released textures and staging buffers live until the GPU is done
        // with them. Vulkan drivers also keep them reserved, so large ones are
        // drained before new ones are created.
        let drain = retired >= LARGE || self.uploaded >= LARGE;
        self.throttle(self.vulkan && drain && !self.pending.is_empty())
            .map_err(|e| PresentError::DeviceLost(e.to_string()))?;
        let device = &self.device;
        for (kind, sheet) in self.sheets.iter().enumerate() {
            for p in &sheet.pages {
                if self.textures[kind].iter().any(|(id, _)| *id == p.id) {
                    continue;
                }
                device.push_error_scope(ErrorFilter::OutOfMemory);
                let texture = page(device, FORMATS[kind], p.width, p.height);
                if let Some(e) = pollster::block_on(device.pop_error_scope()) {
                    self.reset_atlas();
                    return Err(PresentError::Limit(e.to_string()));
                }
                self.textures[kind].push((p.id, texture));
                self.group = None;
            }
        }
        let texture = |kind: usize, page: usize| {
            let id = self.sheets[kind].pages.get(page)?.id;
            Some(&self.textures[kind].iter().find(|(t, _)| *t == id)?.1)
        };
        if self.group.is_none() {
            let views: [_; TEXTURES] = std::array::from_fn(|i| {
                texture(i / PAGES, i % PAGES)
                    .unwrap_or(&self.empty)
                    .create_view(&Default::default())
            });
            let entries: [_; TEXTURES + 1] = std::array::from_fn(|i| BindGroupEntry {
                binding: i as u32,
                resource: match i.checked_sub(1) {
                    Some(i) => BindingResource::TextureView(&views[i]),
                    None => self.uniform.as_entire_binding(),
                },
            });
            self.group = Some(device.create_bind_group(&BindGroupDescriptor {
                label: None,
                layout: &self.pipeline.get_bind_group_layout(0),
                entries: &entries,
            }));
        }
        for (kind, u) in (0..)
            .zip(&self.sheets)
            .flat_map(|(k, s)| s.uploads().map(move |u| (k, u)))
        {
            let [sx, sy, width, height] = u.part;
            let (data, texel): (&[u8], u32) = match &u.image.data {
                Data::Color(v) => (bytemuck::cast_slice(v), 4),
                Data::Mask(v) => (v, 1),
            };
            let row = u.image.width * texel;
            self.queue.write_texture(
                TexelCopyTextureInfo {
                    texture: texture(kind, u.page).expect("every page has a texture"),
                    mip_level: 0,
                    origin: Origin3d {
                        x: u.x,
                        y: u.y,
                        z: 0,
                    },
                    aspect: TextureAspect::All,
                },
                data,
                TexelCopyBufferLayout {
                    offset: u64::from(sy) * u64::from(row) + u64::from(sx * texel),
                    bytes_per_row: Some(row),
                    rows_per_image: None,
                },
                Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
            );
        }
        Ok(())
    }
    /// Wait for all submitted draws, or just keep their number bounded.
    fn throttle(&mut self, drain: bool) -> std::result::Result<(), PollError> {
        #[cfg(test)]
        let before = std::time::Instant::now();
        if drain {
            self.device.poll(PollType::wait_indefinitely())?;
            self.pending.clear();
            #[cfg(test)]
            {
                self.retirement = Some(before.elapsed());
            }
            return Ok(());
        }
        // Limit driver command pools even on cache hits without draining the
        // two newer draws of a window. Windowless targets have no present
        // throttle.
        let limit = 3 * self.sheets[0].views().max(1);
        let excess = (self.pending.len() + 1).saturating_sub(limit);
        if let Some(last) = self.pending.drain(..excess).next_back() {
            self.device.poll(PollType::Wait {
                submission_index: Some(last),
                timeout: None,
            })?;
            #[cfg(test)]
            {
                self.throttle = Some(before.elapsed());
            }
        }
        Ok(())
    }
    fn submit(&mut self, scene: &Scene, view: &TextureView) {
        let device = &self.device;
        let bytes: &[u8] = bytemuck::cast_slice(&self.instances);
        // Grow in powers of two and shrink by the rules of the atlas.
        let needed = bytes.len().max(256) as u32;
        let size = self.buffer.as_ref().map_or(0, |b| b.size() as u32);
        if self.buffer_policy.resize((size, 1), needed, 1) {
            let limit = device.limits().max_buffer_size;
            self.buffer = Some(device.create_buffer(&BufferDescriptor {
                label: None,
                size: u64::from(needed).next_power_of_two().min(limit),
                usage: BufferUsages::VERTEX | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }));
        }
        if self.size != scene.size() {
            self.size = scene.size();
            let (w, h) = self.size;
            let data = [w as f32, h as f32, 0., 0.];
            self.queue
                .write_buffer(&self.uniform, 0, bytemuck::cast_slice(&data));
        }
        let buffer = self.buffer.as_ref().unwrap();
        if !bytes.is_empty() {
            self.queue.write_buffer(buffer, 0, bytes)
        }
        let mut enc = device.create_command_encoder(&Default::default());
        let [r, g, b, a] = scene.clear.map(|v| v as f64 / 255.);
        {
            let mut pass = enc.begin_render_pass(&RenderPassDescriptor {
                color_attachments: &[Some(RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: Operations {
                        load: LoadOp::Clear(Color { r, g, b, a }),
                        store: StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.group, &[]);
            pass.set_vertex_buffer(0, buffer.slice(..));
            pass.draw(0..6, 0..self.instances.len() as u32);
        }
        let submitted = self.queue.submit([enc.finish()]);
        if self.vulkan {
            self.pending.push_back(submitted);
        }
    }
}
#[cfg(test)]
mod tests;
