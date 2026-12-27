//! Hardware backend. The same ordered scene remains available for CPU fallback.
use super::{Image, Scene};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use std::{collections::HashMap, sync::Weak};
use wgpu::*;

type Result<T> = std::result::Result<T, String>;
type InstanceData = [f32; 18];

/// Why a frame was not presented. Hosts react differently to each case.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum PresentError {
    /// The device is gone or unusable. Build a new one.
    DeviceLost(String),
    /// The surface was temporarily unavailable. The device is healthy, so
    /// draw again later.
    Surface(String),
    /// This scene cannot be drawn within device limits. A new device would
    /// fail in the same way.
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

pub struct Gpu {
    surface: Surface<'static>,
    config: SurfaceConfiguration,
    renderer: Renderer,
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
        let mut config = surface
            .get_default_config(&adapter, 1, 1)
            .ok_or("no surface configuration")?;
        // Use the same byte-space compositing convention as the CPU path.
        config.format = surface
            .get_capabilities(&adapter)
            .formats
            .into_iter()
            .find(|f| matches!(f, TextureFormat::Bgra8Unorm | TextureFormat::Rgba8Unorm))
            .ok_or("no compatible unorm surface")?;
        if profiling {
            eprintln!("{:?}", adapter.get_info());
            checkpoint("adapter", None, 0);
        }
        let renderer = Renderer::new(adapter, config.format, profiling)?;
        if profiling {
            checkpoint("pipeline", Some(&renderer.device), 0);
        }
        Ok(Self {
            surface,
            config,
            renderer,
            configured: false,
            profiling,
        })
    }
    /// Install a one-time wake hook for event loops that sleep between frames.
    /// The hook may run on a driver thread and must only enqueue work.
    pub fn on_device_lost(&self, wake: impl Fn() + Send + Sync + 'static) {
        if self.renderer.wake.set(Box::new(wake)).is_ok() && self.renderer.failed() {
            self.renderer.wake.get().unwrap()();
        }
    }

    /// Explicitly retire this device. Subsequent presentations report loss.
    pub fn destroy_device(&self) {
        self.renderer.lost.store(true, Ordering::Release);
        self.renderer.device.destroy();
    }

    /// Unpadded atlas bytes queued by the most recent successful frame.
    pub fn last_image_upload_bytes(&self) -> u64 {
        self.renderer.uploaded
    }
    pub fn present(&mut self, scene: &Scene) -> std::result::Result<(), PresentError> {
        let (width, height) = scene.size();
        let device = &self.renderer.device;
        if self.renderer.failed() {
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
        if let Err(e) = self.renderer.draw(scene, &view) {
            return Err(if self.renderer.failed() {
                PresentError::DeviceLost(e)
            } else {
                PresentError::Limit(e)
            });
        }
        if self.profiling {
            checkpoint("submit", Some(&self.renderer.device), 0);
        }
        frame.present();
        if self.profiling && std::env::var_os("NATIVYRA_TIME_STARTUP").is_some() {
            checkpoint("present", None, 0);
            self.profiling = false;
        }
        if self.profiling {
            let r = &self.renderer;
            r.device
                .poll(PollType::wait_indefinitely())
                .map_err(|e| PresentError::DeviceLost(e.to_string()))?;
            let texture = &r.atlas.as_ref().unwrap().0;
            let owned = u64::from(texture.width()) * u64::from(texture.height()) * 4
                + r.buffer.as_ref().unwrap().size();
            checkpoint("present", Some(&r.device), owned);
            self.profiling = false;
        }
        Ok(())
    }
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

// Weak identities prevent address reuse without retaining image pixels.
struct Placement {
    image: Weak<Image>,
    x: u32,
    y: u32,
}

#[derive(Default)]
struct AtlasLayout {
    current: HashMap<usize, Placement>,
    previous: HashMap<usize, Placement>,
    x: u32,
    y: u32,
    row: u32,
}
impl AtlasLayout {
    fn begin(&mut self) {
        self.current.clear();
        self.x = 0;
        self.y = 0;
        self.row = 1;
    }
    fn place(&mut self, im: &Arc<Image>, width: u32, max: u32) -> Result<(f32, f32, f32)> {
        let key = Arc::as_ptr(im) as usize;
        if let Some(p) = self.current.get(&key) {
            return Ok((p.x as f32, p.y as f32, 1.));
        }
        if self.x + im.width > width {
            self.x = 0;
            self.y += self.row;
            self.row = 0;
        }
        if im.height > max - self.y {
            return Err("atlas full".into());
        }
        let (x, y) = (self.x, self.y);
        self.row = self.row.max(im.height);
        self.x += im.width;
        self.current.insert(
            key,
            Placement {
                image: Arc::downgrade(im),
                x,
                y,
            },
        );
        Ok((x as f32, y as f32, 1.))
    }
    fn uploads(&self) -> impl Iterator<Item = &Placement> {
        self.current.iter().filter_map(|(key, p)| {
            let unchanged = self
                .previous
                .get(key)
                .is_some_and(|old| old.x == p.x && old.y == p.y && old.image.ptr_eq(&p.image));
            (!unchanged).then_some(p)
        })
    }
    fn finish(&mut self) {
        std::mem::swap(&mut self.current, &mut self.previous);
        self.current.clear();
    }
}

// Keep immediate reclamation for one-off large scenes. If the very next
// frame grows again, require two small frames before shrinking again.
#[derive(Default)]
enum AtlasPolicy {
    #[default]
    Stable,
    JustShrank,
    Alternating,
    SmallOnce,
}

impl AtlasPolicy {
    fn resize(&mut self, (w, h): (u32, u32), width: u32, height: u32) -> bool {
        use AtlasPolicy::*;
        if w < width || h < height {
            if !matches!(self, Stable) {
                *self = Alternating;
            }
            return true;
        }
        if w * h >= 1024 * 1024 && w * h > 4 * width * height {
            if matches!(self, Alternating) {
                *self = SmallOnce;
                return false;
            }
            *self = JustShrank;
            return true;
        }
        *self = match self {
            SmallOnce | Alternating => Alternating,
            _ => Stable,
        };
        false
    }
}

type WakeHook = std::sync::OnceLock<Box<dyn Fn() + Send + Sync>>;

// Keep placement history with its texture so swaps never skip a required upload.
struct SpareAtlas {
    atlas: (Texture, BindGroup),
    previous: HashMap<usize, Placement>,
    age: u8,
}

struct Renderer {
    wake: Arc<WakeHook>,
    policy: AtlasPolicy,
    device: Device,
    queue: Queue,
    pipeline: RenderPipeline,
    lost: Arc<AtomicBool>,
    instances: Vec<InstanceData>,
    buffer: Option<Buffer>,
    layout: AtlasLayout,
    uploaded: u64,
    #[cfg(test)]
    retirement: Option<std::time::Duration>,
    #[cfg(test)]
    throttle: Option<std::time::Duration>,
    vulkan: bool,
    pending: std::collections::VecDeque<SubmissionIndex>,
    spare: Option<SpareAtlas>,
    atlas: Option<(Texture, BindGroup)>,
}

impl Renderer {
    fn new(adapter: Adapter, format: TextureFormat, profiling: bool) -> Result<Self> {
        let (device, queue) = pollster::block_on(adapter.request_device(&DeviceDescriptor {
            memory_hints: MemoryHints::MemoryUsage,
            required_limits: Limits::downlevel_defaults().using_resolution(adapter.limits()),
            ..Default::default()
        }))
        .map_err(|e| e.to_string())?;
        if profiling {
            checkpoint("device", Some(&device), 0);
        }
        let lost = Arc::new(AtomicBool::new(false));
        let flag = lost.clone();
        let wake = Arc::new(WakeHook::new());
        let notify = wake.clone();
        device.set_device_lost_callback(move |_, _| {
            flag.store(true, Ordering::Release);
            if let Some(wake) = notify.get() {
                wake();
            }
        });
        let flag = lost.clone();
        device.on_uncaptured_error(Arc::new(move |e| {
            eprintln!("Nativyra GPU error: {e}");
            flag.store(true, Ordering::Release)
        }));
        device.push_error_scope(ErrorFilter::Validation);
        let shader = device.create_shader_module(include_wgsl!("scene.wgsl"));
        let pipeline=device.create_render_pipeline(&RenderPipelineDescriptor{
            label:Some("Nativyra"),layout:None,
            vertex:VertexState{module:&shader,entry_point:Some("vertex"),compilation_options:Default::default(),
            buffers:&[VertexBufferLayout{array_stride:size_of::<InstanceData>() as u64,step_mode:VertexStepMode::Instance,
            attributes:&vertex_attr_array![0=>Float32x4,1=>Float32x4,2=>Float32x4,3=>Float32x4,4=>Float32x2]}]},
            primitive:Default::default(),depth_stencil:None,multisample:Default::default(),
            fragment:Some(FragmentState{module:&shader,entry_point:Some("fragment"),compilation_options:Default::default(),
            targets:&[Some(ColorTargetState{format,blend:Some(BlendState::ALPHA_BLENDING),write_mask:ColorWrites::ALL})]}),
            multiview:None,cache:None
        });
        if let Some(e) = pollster::block_on(device.pop_error_scope()) {
            return Err(e.to_string());
        }
        Ok(Self {
            device,
            queue,
            pipeline,
            lost,
            wake,
            instances: Vec::new(),
            buffer: None,
            policy: AtlasPolicy::default(),
            pending: Default::default(),
            spare: None,
            atlas: None,
            layout: AtlasLayout::default(),
            uploaded: 0,
            #[cfg(test)]
            retirement: None,
            #[cfg(test)]
            throttle: None,
            vulkan: adapter.get_info().backend == Backend::Vulkan,
        })
    }
    fn failed(&self) -> bool {
        self.lost.load(Ordering::Acquire)
    }
    fn draw(&mut self, scene: &Scene, view: &TextureView) -> Result<()> {
        let device = &self.device;
        let max = device.limits().max_texture_dimension_2d.min(4096);
        let width = scene
            .items
            .iter()
            .filter_map(|i| i.image.as_ref().map(|im| im.width))
            .max()
            .unwrap_or(1)
            .max(512);
        if width > max
            || scene.items.len() as u64
                > device.limits().max_buffer_size / size_of::<InstanceData>() as u64
        {
            return Err("scene exceeds GPU budget".into());
        }
        self.instances.clear();
        self.layout.begin();
        for item in &scene.items {
            let r = item.rect;
            let c = item.clip;
            let [red, g, b, a] = item.color.map(|v| v as f32 / 255.);
            let (u, v, image) = if let Some(im) = &item.image {
                self.layout.place(im, width, max)?
            } else {
                (0., 0., 0.)
            };
            self.instances.push([
                r.x,
                r.y,
                r.w,
                r.h,
                c.x,
                c.y,
                c.w,
                c.h,
                red,
                g,
                b,
                a,
                item.radius,
                u,
                v,
                image,
                scene.width as f32,
                scene.height as f32,
            ]);
        }
        let height = self.layout.y + self.layout.row;
        // A rapid regrowth after reclamation identifies alternating scenes.
        // Save the small atlas only for Vulkan pairs bounded to 8 + 1 MiB.
        const LARGE: u32 = 1024 * 1024;
        let mut retire = false;
        if let Some(spare) = &mut self.spare {
            let t = &spare.atlas.0;
            if (t.width(), t.height()) == (width, height) {
                std::mem::swap(self.atlas.as_mut().unwrap(), &mut spare.atlas);
                std::mem::swap(&mut self.layout.previous, &mut spare.previous);
                spare.age = 0;
                // Changed content still needs staging space. Bound outstanding
                // large uploads even when the texture itself can be reused.
                retire = width * height >= LARGE && self.layout.uploads().next().is_some();
            } else {
                spare.age += 1;
                if spare.age >= 2 {
                    retire = t.width() * t.height() >= LARGE;
                    self.spare = None;
                }
            }
        }
        let resize = self
            .atlas
            .as_ref()
            .is_none_or(|(t, _)| self.policy.resize((t.width(), t.height()), width, height));
        if resize && self.vulkan {
            if let Some(spare) = self.spare.take() {
                let t = spare.atlas.0;
                retire |= t.width() * t.height() >= LARGE;
            }
            if let Some((t, _)) = &self.atlas {
                let pixels = t.width() * t.height();
                retire |= pixels >= LARGE;
                if matches!(self.policy, AtlasPolicy::Alternating)
                    && pixels <= LARGE / 4
                    && (LARGE..=2 * LARGE).contains(&(width * height))
                {
                    self.spare = Some(SpareAtlas {
                        atlas: self.atlas.take().unwrap(),
                        previous: std::mem::take(&mut self.layout.previous),
                        age: 0,
                    });
                }
            }
        }
        if retire {
            #[cfg(test)]
            let before = std::time::Instant::now();
            device
                .poll(PollType::wait_indefinitely())
                .map_err(|e| e.to_string())?;
            #[cfg(test)]
            {
                self.retirement = Some(before.elapsed());
            }
            self.pending.clear();
        } else if self.pending.len() == 3 {
            // Limit driver command pools even on cache hits without draining
            // the two newer draws. Windowless targets have no present throttle.
            #[cfg(test)]
            let before = std::time::Instant::now();
            device
                .poll(PollType::Wait {
                    submission_index: self.pending.pop_front(),
                    timeout: None,
                })
                .map_err(|e| e.to_string())?;
            #[cfg(test)]
            {
                self.throttle = Some(before.elapsed());
            }
        }
        if resize {
            let texture = device.create_texture(&TextureDescriptor {
                label: Some("image atlas"),
                size: Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: TextureDimension::D2,
                format: TextureFormat::Rgba8Unorm,
                usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
                view_formats: &[],
            });
            let group = device.create_bind_group(&BindGroupDescriptor {
                label: None,
                layout: &self.pipeline.get_bind_group_layout(0),
                entries: &[BindGroupEntry {
                    binding: 0,
                    resource: BindingResource::TextureView(
                        &texture.create_view(&Default::default()),
                    ),
                }],
            });
            self.atlas = Some((texture, group));
            self.layout.previous.clear();
        }
        let (texture, group) = self.atlas.as_ref().unwrap();
        self.uploaded = 0;
        for p in self.layout.uploads() {
            let im = p.image.upgrade().expect("scene holds the image");
            self.uploaded += im.pixels.len() as u64 * 4;
            self.queue.write_texture(
                TexelCopyTextureInfo {
                    texture,
                    mip_level: 0,
                    origin: Origin3d {
                        x: p.x,
                        y: p.y,
                        z: 0,
                    },
                    aspect: TextureAspect::All,
                },
                bytemuck::cast_slice(&im.pixels),
                TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(im.width * 4),
                    rows_per_image: None,
                },
                Extent3d {
                    width: im.width,
                    height: im.height,
                    depth_or_array_layers: 1,
                },
            );
        }
        self.layout.finish();
        let bytes: &[u8] = bytemuck::cast_slice(&self.instances);
        if self
            .buffer
            .as_ref()
            .is_none_or(|b| b.size() < bytes.len() as u64)
        {
            self.buffer = Some(device.create_buffer(&BufferDescriptor {
                label: None,
                size: bytes.len().max(256) as u64,
                usage: BufferUsages::VERTEX | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }));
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
            pass.set_bind_group(0, group, &[]);
            pass.set_vertex_buffer(0, buffer.slice(..));
            pass.draw(0..6, 0..self.instances.len() as u32);
        }
        let submitted = self.queue.submit([enc.finish()]);
        if self.vulkan {
            self.pending.push_back(submitted);
        }
        if self.failed() {
            return Err("GPU lost".into());
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Image, rgb};
    use nativyra_core::Rect;

    #[test]
    fn alternating_sizes_stop_reallocating_until_demand_settles() {
        let mut policy = AtlasPolicy::default();
        let mut size = (1024, 1024);
        let mut replacements = 0;
        for next in [(512, 6), (1024, 1024)].into_iter().cycle().take(40) {
            if policy.resize(size, next.0, next.1) {
                size = next;
                replacements += 1;
            }
            assert!(size.0 >= next.0 && size.1 >= next.1);
        }
        assert_eq!(replacements, 2);
        assert!(!policy.resize(size, 512, 6));
        assert!(policy.resize(size, 512, 6));
        assert!(!policy.resize((512, 6), 512, 6));
        assert!(policy.resize((512, 6), 513, 1));
    }

    #[test]
    fn repacking_invalidates_only_moved_images() {
        let image = || Arc::new(Image::new(4, 4, vec![rgb(1); 16]).unwrap());
        let (a, b, c) = (image(), image(), image());
        let mut layout = AtlasLayout::default();
        for (images, count) in [
            (vec![&a, &a, &b], 2),
            (vec![&a, &b], 0),
            (vec![&a, &c], 1),
            (vec![&c, &a], 2),
        ] {
            layout.begin();
            for im in images {
                layout.place(im, 8, 4).unwrap();
            }
            assert_eq!(layout.uploads().count(), count);
            assert!(layout.place(&image(), 8, 4).is_err());
            layout.finish();
        }
        assert_eq!(Arc::strong_count(&a), 1);
    }

    #[test]
    #[ignore = "requires a native hardware GPU"]
    fn hardware_readback() {
        exercise_gpu(None);
    }

    #[test]
    #[ignore = "long-running hardware GPU memory test"]
    fn hardware_soak() {
        let seconds = std::env::var("NV_SOAK_SECONDS").map_or(3600, |s| s.parse().unwrap());
        assert!(seconds > 0);
        exercise_gpu(Some(std::time::Duration::from_secs(seconds)));
    }

    fn exercise_gpu(duration: Option<std::time::Duration>) {
        let adapter = select(
            &native_instance(Backends::from_env().unwrap_or_else(Backends::all)).unwrap(),
            None,
        )
        .unwrap();
        eprintln!("{:?}", adapter.get_info());
        let format = TextureFormat::Rgba8Unorm;
        let mut renderer = Renderer::new(adapter, format, false).unwrap();
        let mut scene = Scene::new(64, 32, 0x112233);
        scene.fill(Rect::new(5., 4., 48., 21.), 8., rgb(0x00adde));
        scene.fill_clipped(
            Rect::new(0., 0., 50., 32.),
            0.,
            [255, 91, 23, 128],
            Rect::new(20., 10., 33., 12.),
        );
        scene.blit(
            10.,
            8.,
            Arc::new(Image::new(8, 6, vec![rgb(0xdeadbe); 48]).unwrap()),
            scene.bounds(),
        );
        let size = Extent3d {
            width: 64,
            height: 32,
            depth_or_array_layers: 1,
        };
        let target = renderer.device.create_texture(&TextureDescriptor {
            label: None,
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format,
            usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = target.create_view(&Default::default());
        let mut large = Scene::new(64, 32, 0);
        large.blit(
            0.,
            0.,
            Arc::new(Image::new(1024, 1024, vec![rgb(0); 1024 * 1024]).unwrap()),
            large.bounds(),
        );
        renderer.draw(&large, &view).unwrap();
        assert_eq!(renderer.uploaded, 4 * 1024 * 1024);
        renderer.draw(&scene, &view).unwrap();
        assert_eq!(renderer.atlas.as_ref().unwrap().0.height(), 6);
        assert_eq!(renderer.uploaded, 192);
        renderer.draw(&scene, &view).unwrap();
        assert_eq!(renderer.uploaded, 0);
        renderer.draw(&large, &view).unwrap();
        renderer.draw(&scene, &view).unwrap();
        for cycle in 0..4 {
            renderer.retirement = None;
            renderer.draw(&large, &view).unwrap();
            if renderer.vulkan {
                assert_eq!(
                    renderer.uploaded,
                    if cycle == 0 { 4 * 1024 * 1024 } else { 0 }
                );
            }
            renderer.draw(&scene, &view).unwrap();
            if renderer.vulkan {
                assert!(renderer.retirement.is_none());
                assert_eq!(renderer.uploaded, 0);
                assert!(renderer.spare.is_some());
                assert!(renderer.pending.len() <= 3);
            } else {
                assert_eq!(renderer.atlas.as_ref().unwrap().0.height(), 1024);
            }
        }
        renderer.draw(&scene, &view).unwrap();
        assert_eq!(renderer.atlas.as_ref().unwrap().0.height(), 6);
        if renderer.vulkan {
            assert_eq!(renderer.uploaded, 0);
            renderer.draw(&scene, &view).unwrap();
            assert!(renderer.spare.is_none());
            assert!(renderer.retirement.is_some());
            renderer.draw(&large, &view).unwrap();
            renderer.draw(&scene, &view).unwrap();
            let mut changed = Scene::new(64, 32, 0);
            changed.blit(
                0.,
                0.,
                Arc::new(Image::new(1024, 1024, vec![rgb(1); 1024 * 1024]).unwrap()),
                changed.bounds(),
            );
            renderer.retirement = None;
            renderer.draw(&changed, &view).unwrap();
            assert_eq!(renderer.uploaded, 4 * 1024 * 1024);
            assert!(renderer.retirement.is_some());
            renderer.draw(&scene, &view).unwrap();
        } else {
            assert_eq!(renderer.uploaded, 192);
        }
        if let Some(duration) = duration {
            let start = std::time::Instant::now();
            let mut baseline = None;
            // Offscreen draws have no swapchain to throttle outstanding uploads.
            let burst = std::env::var_os("NV_SOAK_BURST").is_some();
            let trace = std::env::var_os("NV_SOAK_TRACE").is_some();
            let mut cycles = 0;
            let mut timings = [Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new()];
            let mut peak = (0, 0, 0);
            loop {
                for _ in 0..16 {
                    for (i, frame) in [&large, &scene, &scene].into_iter().enumerate() {
                        let before = (trace && cycles < 8192).then(std::time::Instant::now);
                        renderer.retirement = None;
                        renderer.throttle = None;
                        renderer.draw(frame, &view).unwrap();
                        if let Some(before) = before {
                            timings[i].push(before.elapsed().as_nanos() as u64);
                            if let Some(wait) = renderer.retirement {
                                timings[3].push(wait.as_nanos() as u64);
                            }
                            if let Some(wait) = renderer.throttle {
                                timings[4].push(wait.as_nanos() as u64);
                            }
                        }
                        if trace {
                            let c = renderer.device.get_internal_counters().hal;
                            peak.0 = peak.0.max(c.buffer_memory.read());
                            peak.1 = peak.1.max(c.texture_memory.read());
                            peak.2 = peak.2.max(c.memory_allocations.read());
                        }
                    }
                    if !burst {
                        renderer.device.poll(PollType::wait_indefinitely()).unwrap();
                    }
                    cycles += 1;
                }
                renderer.device.poll(PollType::wait_indefinitely()).unwrap();
                if trace && (cycles == 16 || cycles % 256 == 0) {
                    let c = renderer.device.get_internal_counters().hal;
                    eprintln!(
                        "cycles={cycles} peak={peak:?} drained={:?}",
                        (
                            c.buffer_memory.read(),
                            c.texture_memory.read(),
                            c.memory_allocations.read()
                        )
                    );
                }
                assert!(!renderer.failed());
                assert_eq!(renderer.atlas.as_ref().unwrap().0.height(), 6);
                if let Some(report) = renderer.device.generate_allocator_report() {
                    let live = report.total_allocated_bytes;
                    let reserved = report.total_reserved_bytes;
                    let (a, b) = *baseline.get_or_insert((live, reserved));
                    eprintln!("cycles={cycles} live={live} reserved={reserved}");
                    assert!(live <= a + 8 * 1024 * 1024 && reserved <= b + 128 * 1024 * 1024);
                } else {
                    assert!(
                        std::env::var_os("NV_EXTERNAL_MONITOR").is_some(),
                        "backend lacks allocator telemetry, run tests/windows_soak.py"
                    );
                }
                if start.elapsed() >= duration {
                    for (name, mut samples) in ["grow", "small1", "small2", "wait", "throttle"]
                        .into_iter()
                        .zip(timings)
                    {
                        if !samples.is_empty() {
                            samples.sort_unstable();
                            let n = samples.len();
                            let percentile = |p: usize| samples[(n * p).div_ceil(100) - 1];
                            eprintln!(
                                "{name} n={n} ns p50={} p95={} p99={} max={} total={}",
                                percentile(50),
                                percentile(95),
                                percentile(99),
                                samples[n - 1],
                                samples.iter().sum::<u64>()
                            );
                        }
                    }
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(250));
            }
        }
        let device = &renderer.device;
        let buffer = device.create_buffer(&BufferDescriptor {
            label: None,
            size: 8192,
            usage: BufferUsages::MAP_READ | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut enc = device.create_command_encoder(&Default::default());
        enc.copy_texture_to_buffer(
            target.as_image_copy(),
            TexelCopyBufferInfo {
                buffer: &buffer,
                layout: TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(256),
                    rows_per_image: None,
                },
            },
            size,
        );
        renderer.queue.submit([enc.finish()]);
        let (send, recv) = std::sync::mpsc::channel();
        buffer
            .slice(..)
            .map_async(MapMode::Read, move |r| send.send(r).unwrap());
        device.poll(PollType::wait_indefinitely()).unwrap();
        recv.recv().unwrap().unwrap();
        let mut cpu = vec![0; 2048];
        scene.paint(&mut cpu, scene.bounds()).unwrap();
        let bytes = buffer.slice(..).get_mapped_range();
        for (i, (gpu, expected)) in bytes.as_chunks::<4>().0.iter().zip(cpu).enumerate() {
            for (actual, want) in gpu.iter().zip(rgb(expected)) {
                assert!(
                    actual.abs_diff(want) <= 2,
                    "pixel {i}: {gpu:?} vs {expected:06x}"
                );
            }
        }
    }
}
