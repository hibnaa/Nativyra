use super::*;
use crate::{Image, rgb};
use nativyra_core::Rect;
use std::sync::{Mutex, MutexGuard, PoisonError};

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

fn software() -> bool {
    std::env::var_os("NATIVYRA_TEST_SOFTWARE_ADAPTER").is_some_and(|v| v == "1")
}
/// Held while a test owns graphics objects. Drivers and the Vulkan loader can
/// crash while other threads create and destroy instances, as parallel tests do.
fn exclusive() -> MutexGuard<'static, ()> {
    static GPU: Mutex<()> = Mutex::new(());
    // A failed test must not fail the others.
    GPU.lock().unwrap_or_else(PoisonError::into_inner)
}
/// Hardware only, as in production, unless a software rasterizer such as WARP
/// or llvmpipe is explicitly requested for machines without a GPU.
fn adapter() -> Adapter {
    let instance = native_instance(Backends::from_env().unwrap_or_else(Backends::all)).unwrap();
    let adapter = if software() {
        pollster::block_on(instance.request_adapter(&RequestAdapterOptions {
            force_fallback_adapter: true,
            ..Default::default()
        }))
        .unwrap()
    } else {
        select(&instance, None).unwrap()
    };
    eprintln!("{:?}", adapter.get_info());
    adapter
}

/// Renders scenes into a readable texture instead of a window.
struct Offscreen {
    renderer: Renderer,
    target: Texture,
    view: TextureView,
    /// Fields drop in this order, so this has to stay the last one.
    _exclusive: MutexGuard<'static, ()>,
}
impl Offscreen {
    fn new(width: u32, height: u32) -> Self {
        let exclusive = exclusive();
        let renderer = Renderer::new(&adapter(), TextureFormat::Rgba8Unorm, false).unwrap();
        let (target, view) = Self::on(renderer.device.clone(), width, height);
        Self {
            renderer,
            target,
            view,
            _exclusive: exclusive,
        }
    }
    fn on(device: Device, width: u32, height: u32) -> (Texture, TextureView) {
        let target = device.create_texture(&TextureDescriptor {
            label: None,
            size: Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: TextureFormat::Rgba8Unorm,
            usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = target.create_view(&Default::default());
        (target, view)
    }
    /// The target must hold `scene`. Every channel may differ by `tolerance`.
    fn matches_cpu(&self, scene: &Scene, tolerance: u8) {
        let device = &self.renderer.device;
        let size = self.target.size();
        let stride = (size.width * 4).next_multiple_of(COPY_BYTES_PER_ROW_ALIGNMENT);
        let buffer = device.create_buffer(&BufferDescriptor {
            label: None,
            size: u64::from(stride * size.height),
            usage: BufferUsages::MAP_READ | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut enc = device.create_command_encoder(&Default::default());
        enc.copy_texture_to_buffer(
            self.target.as_image_copy(),
            TexelCopyBufferInfo {
                buffer: &buffer,
                layout: TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(stride),
                    rows_per_image: None,
                },
            },
            size,
        );
        self.renderer.queue.submit([enc.finish()]);
        let (send, recv) = std::sync::mpsc::channel();
        buffer
            .slice(..)
            .map_async(MapMode::Read, move |r| send.send(r).unwrap());
        device.poll(PollType::wait_indefinitely()).unwrap();
        recv.recv().unwrap().unwrap();
        let mut cpu = vec![0; (size.width * size.height) as usize];
        scene.paint(&mut cpu, scene.bounds()).unwrap();
        let bytes = buffer.slice(..).get_mapped_range();
        let rows = bytes.chunks(stride as usize);
        for (y, (row, cpu)) in rows.zip(cpu.chunks(size.width as usize)).enumerate() {
            for (x, (gpu, &expected)) in row.as_chunks::<4>().0.iter().zip(cpu).enumerate() {
                let off = |(a, b): (&u8, u8)| a.abs_diff(b) > tolerance;
                assert!(
                    !gpu.iter().zip(rgb(expected)).any(off),
                    "pixel {x},{y}: {gpu:?} vs {expected:06x}"
                );
            }
        }
    }
}

#[test]
#[ignore = "requires a GPU or NATIVYRA_TEST_SOFTWARE_ADAPTER=1"]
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
    let mut screen = Offscreen::new(64, 32);
    let Offscreen { renderer, view, .. } = &mut screen;
    let view = &*view;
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
    let mut large = Scene::new(64, 32, 0);
    large.blit(
        0.,
        0.,
        Arc::new(Image::new(1024, 1024, vec![rgb(0); 1024 * 1024]).unwrap()),
        large.bounds(),
    );
    const LARGE_IMAGE: u64 = 4 * 1024 * 1024;
    const SMALL_ATLAS: u64 = 256 * 1024;
    renderer.draw(0, &large, view).unwrap();
    assert_eq!(renderer.uploaded, LARGE_IMAGE);
    renderer.draw(0, &scene, view).unwrap();
    assert_eq!(renderer.atlas_bytes(), SMALL_ATLAS);
    assert_eq!(renderer.uploaded, 192);
    renderer.draw(0, &scene, view).unwrap();
    assert_eq!(renderer.uploaded, 0);
    renderer.draw(0, &large, view).unwrap();
    assert_eq!(renderer.uploaded, LARGE_IMAGE);
    renderer.draw(0, &scene, view).unwrap();
    // Alternating scenes share the atlas without uploads or waits.
    for _ in 0..4 {
        renderer.retirement = None;
        for frame in [&large, &scene] {
            renderer.draw(0, frame, view).unwrap();
            assert_eq!(renderer.uploaded, 0);
            assert!(renderer.pending.len() <= 3);
        }
        assert!(renderer.retirement.is_none());
        assert_eq!(renderer.atlas_bytes(), SMALL_ATLAS + LARGE_IMAGE);
    }
    renderer.draw(0, &scene, view).unwrap();
    assert_eq!(renderer.atlas_bytes(), SMALL_ATLAS);
    assert_eq!(renderer.uploaded, 192);
    assert_eq!(renderer.retirement.is_some(), renderer.vulkan);
    renderer.draw(0, &large, view).unwrap();
    renderer.draw(0, &scene, view).unwrap();
    // Changed content still needs staging space, so large uploads wait even
    // when the texture itself can be reused.
    let mut changed = Scene::new(64, 32, 0);
    changed.blit(
        0.,
        0.,
        Arc::new(Image::new(1024, 1024, vec![rgb(1); 1024 * 1024]).unwrap()),
        changed.bounds(),
    );
    renderer.retirement = None;
    renderer.draw(0, &changed, view).unwrap();
    assert_eq!(renderer.uploaded, LARGE_IMAGE);
    assert_eq!(renderer.atlas_bytes(), SMALL_ATLAS + LARGE_IMAGE);
    assert_eq!(renderer.retirement.is_some(), renderer.vulkan);
    renderer.draw(0, &scene, view).unwrap();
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
                    renderer.draw(0, frame, view).unwrap();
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
            // The pattern settles on one allocation for both scenes.
            assert!(renderer.atlas_bytes() <= SMALL_ATLAS + LARGE_IMAGE);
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
    for _ in 0..17 {
        renderer.draw(0, &scene, view).unwrap();
    }
    assert_eq!(renderer.atlas_bytes(), SMALL_ATLAS);
    screen.matches_cpu(&scene, 2);
}

/// Every pixel differs from its neighbors.
fn pattern(w: u32, h: u32, seed: u32) -> Arc<Image> {
    let color = |i: u32| rgb((i + seed).wrapping_mul(0x9e37_79b1) >> 8);
    Arc::new(Image::new(w, h, (0..w * h).map(color).collect()).unwrap())
}

#[test]
#[ignore = "requires a GPU or NATIVYRA_TEST_SOFTWARE_ADAPTER=1"]
fn scrolling_uploads_only_new_images() {
    let mut screen = Offscreen::new(200, 240);
    let row = |i: u32| [pattern(90, 20, i * 2), pattern(70, 20, i * 2 + 1)];
    let mut rows: std::collections::VecDeque<_> = (0..12).map(row).collect();
    for i in 0..300 {
        let mut scene = Scene::new(200, 240, 0);
        for (y, [a, b]) in rows.iter().enumerate() {
            scene.blit(3., y as f32 * 20., a.clone(), scene.bounds());
            scene.blit(101., y as f32 * 20., b.clone(), scene.bounds());
        }
        screen.renderer.draw(0, &scene, &screen.view).unwrap();
        let new = if i == 0 { 12 } else { 1 };
        assert_eq!(screen.renderer.uploaded, new * 160 * 20 * 4, "{i}");
        if i % 50 == 0 || i == 299 {
            screen.matches_cpu(&scene, 0);
        }
        rows.pop_front();
        rows.push_back(row(i + 12));
    }
}

#[test]
#[ignore = "requires a GPU or NATIVYRA_TEST_SOFTWARE_ADAPTER=1"]
fn full_pages_continue_on_others_in_paint_order() {
    let mut screen = Offscreen::new(300, 300);
    screen.renderer.sheets = [Sheet::new(256), Sheet::new(256)];
    // Overlapping images from all four pages, mixed with shapes.
    let images: Vec<_> = (0..16).map(|i| pattern(128, 128, i)).collect();
    let mut scene = Scene::new(300, 300, 0x204060);
    for (i, im) in images.iter().enumerate() {
        let at = i as f32 * 11.;
        scene.blit(at, at, im.clone(), scene.bounds());
        scene.fill(Rect::new(at, 40., 9., 200.), 3., [255, 0, i as u8, 128]);
    }
    screen.renderer.draw(0, &scene, &screen.view).unwrap();
    assert_eq!(screen.renderer.sheets[1].pages.len(), 4);
    screen.matches_cpu(&scene, 1);
    // Beyond the budget the scene fails alone and the renderer stays usable.
    let mut over = Scene::new(300, 300, 0);
    for im in images.iter().chain([&pattern(100, 100, 99)]) {
        over.blit(0., 0., im.clone(), over.bounds());
    }
    let failed = screen.renderer.draw(0, &over, &screen.view);
    assert!(matches!(failed, Err(PresentError::Limit(_))), "{failed:?}");
    assert!(!screen.renderer.failed());
    screen.renderer.draw(0, &scene, &screen.view).unwrap();
    screen.matches_cpu(&scene, 1);
}

#[test]
#[ignore = "requires a GPU or NATIVYRA_TEST_SOFTWARE_ADAPTER=1"]
fn very_wide_and_tall_images() {
    let mut screen = Offscreen::new(320, 200);
    let (wide, tall) = (pattern(16384, 24, 1), pattern(10, 9000, 2));
    let mut uploaded = 0;
    for x in [0., -4000., -8100., -16100.] {
        let mut scene = Scene::new(320, 200, 0);
        scene.blit(x, 5., wide.clone(), scene.bounds());
        scene.blit(300., x, tall.clone(), Rect::new(0., 3., 320., 150.));
        screen.renderer.draw(0, &scene, &screen.view).unwrap();
        uploaded += screen.renderer.uploaded;
        screen.matches_cpu(&scene, 0);
    }
    // Tiles are uploaded once, and only when they become visible.
    assert!(uploaded < 4 * (4 * 4096 * 24 + 3 * 4096 * 10));
}

#[test]
#[ignore = "requires a GPU or NATIVYRA_TEST_SOFTWARE_ADAPTER=1"]
fn instance_buffer_grows_geometrically_and_shrinks() {
    let mut screen = Offscreen::new(64, 64);
    let mut sizes = Vec::new();
    let mut draw = |n: usize| {
        let mut scene = Scene::new(64, 64, 0);
        for i in 0..n {
            let at = Rect::new((i % 60) as f32, (i / 60 % 60) as f32, 3., 3.);
            scene.fill(at, 1., [i as u8, 90, 200, 255]);
        }
        screen.renderer.draw(0, &scene, &screen.view).unwrap();
        let size = screen.renderer.buffer.as_ref().unwrap().size();
        if sizes.last() != Some(&size) {
            sizes.push(size);
        }
        screen.matches_cpu(&scene, 2);
    };
    for n in (0..30_000).step_by(1000) {
        draw(n);
    }
    draw(1);
    assert!(sizes.len() <= 9, "{sizes:?}");
    assert_eq!(sizes[sizes.len() - 2..], [1 << 21, 256]);
}

#[test]
#[ignore = "requires a GPU or NATIVYRA_TEST_SOFTWARE_ADAPTER=1"]
fn tinted_masks_share_one_upload() {
    let mut screen = Offscreen::new(120, 80);
    let coverage = (0..40 * 30).map(|i| (i * 7) as u8).collect();
    let mask = Image::mask(40, 30, coverage, rgb(0xff8000)).unwrap();
    let mut scene = Scene::new(120, 80, 0x203040);
    let tints = [
        rgb(0xff8000),
        rgb(0x00ff00),
        [9, 90, 200, 100],
        [1, 2, 3, 0],
    ];
    for (i, tint) in tints.into_iter().enumerate() {
        let at = i as f32 * 25.;
        scene.blit(at, at * 0.5, pattern(20, 20, i as u32), scene.bounds());
        scene.blit(at, at * 0.5, Arc::new(mask.tinted(tint)), scene.bounds());
    }
    let faded = pattern(20, 20, 7).tinted([0, 0, 0, 77]);
    scene.blit(90., 3., Arc::new(faded), scene.bounds());
    screen.renderer.draw(0, &scene, &screen.view).unwrap();
    assert_eq!(screen.renderer.uploaded, 40 * 30 + 5 * 20 * 20 * 4);
    screen.matches_cpu(&scene, 1);
}

/// Draw in a grid over a pattern, so that blending is part of the comparison.
fn compare(tolerance: u8, side: u32, draw: impl Fn(&mut Scene, f32, f32)) {
    let mut screen = Offscreen::new(400, 300);
    screen.renderer.sheets = [Sheet::new(side), Sheet::new(side)];
    let mut scene = Scene::new(400, 300, 0x406080);
    for i in 0..10 {
        let color = rgb(0x31_7f_c5_u32.wrapping_mul(i + 1) >> 4);
        scene.fill(Rect::new(i as f32 * 40., 0., 20., 300.), 0., color);
    }
    for i in 0..12 {
        let (x, y) = ((i % 4) as f32 * 100., (i / 4) as f32 * 100.);
        // Positions off the pixel grid as well.
        draw(&mut scene, x + i as f32 * 0.37, y + i as f32 * 0.21);
    }
    screen.renderer.draw(0, &scene, &screen.view).unwrap();
    screen.matches_cpu(&scene, tolerance);
}

#[test]
#[ignore = "requires a GPU or NATIVYRA_TEST_SOFTWARE_ADAPTER=1"]
fn borders_and_gradients_match_the_cpu() {
    compare(2, 4096, |s, x, y| {
        let r = Rect::new(x + 5., y + 5., 80., 60.);
        s.border(r, x * 0.1, 1. + y * 0.02, [255, 200, 0, 200], s.bounds());
    });
    // Color and alpha are rounded once more on the CPU.
    compare(2, 4096, |s, x, y| {
        let r = Rect::new(x + 5., y + 5., 80., 60.);
        let (from, to) = ([255, 0, 40, 255], [0, 255, 90, 60]);
        let clip = Rect::new(x, y, 70., 90.);
        s.gradient(r, 12., from, to, x > 200., clip);
    });
}
#[test]
#[ignore = "requires a GPU or NATIVYRA_TEST_SOFTWARE_ADAPTER=1"]
fn shadows_match_the_cpu() {
    compare(2, 4096, |s, x, y| {
        let r = Rect::new(x + 20., y + 20., 55., 40. + y * 0.1);
        s.shadow(r, 6., 2. + x * 0.06, [0, 0, 0, 160], s.bounds());
    });
}
#[test]
#[ignore = "requires a GPU or NATIVYRA_TEST_SOFTWARE_ADAPTER=1"]
fn lines_and_polygons_match_the_cpu() {
    compare(2, 4096, |s, x, y| {
        let to = (x + 90. - y * 0.3, y + 10. + x * 0.2);
        s.line(
            (x + 4., y + 50.),
            to,
            0.5 + x * 0.02,
            [255, 255, 255, 230],
            s.bounds(),
        );
    });
    // Polygons are masks from the same rasterizer.
    compare(1, 4096, |s, x, y| {
        let points = [(5., 9.), (90., 30.), (40., 85.), (45., 40.)];
        let points = points.map(|p| (x + p.0, y + p.1));
        s.polygon(&points, [20, 255, 120, 180], s.bounds());
    });
}
#[test]
#[ignore = "requires a GPU or NATIVYRA_TEST_SOFTWARE_ADAPTER=1"]
fn scaled_images_match_the_cpu() {
    // Neighboring pixels differ by up to 255, which turns the limited
    // precision of the position into the largest possible difference.
    let photo = pattern(37, 23, 5);
    let coverage = (0..500).map(|i| (i * 31) as u8).collect();
    let icon = Arc::new(Image::mask(25, 20, coverage, rgb(0xffe040)).unwrap());
    // With pages of 32 pixels the wider image consists of tiles.
    for side in [4096, 32] {
        compare(3, side, |s, x, y| {
            let r = Rect::new(x + 3., y + 3., 20. + x * 0.2, 50.);
            s.image(r, photo.clone(), y * 0.1, 0.8, s.bounds());
            let r = Rect::new(x + 40., y + 60., 31., 12. + y * 0.1);
            let clip = Rect::new(x + 45., y, 100., 90.);
            s.image(r, icon.clone(), 0., 1., clip);
        });
    }
}

#[test]
#[ignore = "requires a native hardware GPU"]
fn preparing_yields_a_working_renderer() {
    if software() {
        return; // Production code refuses software adapters.
    }
    let _exclusive = exclusive();
    let core = prepare().core.join().unwrap().unwrap();
    assert!(!core.status.failed() && core.format == TextureFormat::Bgra8Unorm);
    drop(core);
    // Dropping an unused handle must not block while its thread is running.
    let (release, wait) = std::sync::mpsc::channel::<()>();
    drop(Prepared {
        core: std::thread::spawn(move || {
            let _ = wait.recv();
            Err("unused".into())
        }),
        done: Default::default(),
    });
    drop(release);
    // Nor fail afterwards. Waiting keeps the device within the lock.
    let unused = prepare();
    while !unused.ready() {
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    drop(unused);
}

#[test]
#[ignore = "requires a GPU or NATIVYRA_TEST_SOFTWARE_ADAPTER=1"]
fn windows_of_different_sizes_share_one_atlas() {
    let mut screen = Offscreen::new(64, 64);
    let mut other = Offscreen::on(screen.renderer.device.clone(), 48, 32);
    let (shared, own) = (pattern(40, 30, 1), pattern(20, 20, 2));
    let mut a = Scene::new(64, 64, 0x102030);
    a.blit(2., 3., shared.clone(), a.bounds());
    let mut b = Scene::new(48, 32, 0);
    b.blit(5., 0., shared, b.bounds());
    b.blit(1., 1., own, b.bounds());
    for (i, texels) in [1200, 400, 0, 0, 0, 0, 0, 0].into_iter().enumerate() {
        let renderer = &mut screen.renderer;
        // Both frames are in flight before either is read.
        let (window, scene, view) = [(1, &a, &screen.view), (2, &b, &other.1)][i % 2];
        renderer.draw(window, scene, view).unwrap();
        assert_eq!(renderer.uploaded, texels * 4, "{i}");
        assert!(renderer.pending.len() <= 6);
        if i % 2 == 1 {
            screen.matches_cpu(&a, 0);
            std::mem::swap(&mut screen.target, &mut other.0);
            screen.matches_cpu(&b, 0);
            std::mem::swap(&mut screen.target, &mut other.0);
        }
    }
    screen.renderer.leave(2);
    screen.renderer.draw(1, &a, &screen.view).unwrap();
    assert!(screen.renderer.pending.len() <= 3 && screen.renderer.uploaded == 0);
}

#[test]
#[ignore = "requires a GPU or NATIVYRA_TEST_SOFTWARE_ADAPTER=1"]
fn unchanged_polygons_are_uploaded_once() {
    let mut screen = Offscreen::new(64, 64);
    for (i, color) in [0xff0000, 0xff0000, 0x00ff00].into_iter().enumerate() {
        // Scenes are built from scratch for every frame.
        let mut scene = Scene::new(64, 64, 0x102030);
        let points = [(3.3, 4.), (60., 20.5), (20., 61.)];
        scene.polygon(&points, rgb(color), scene.bounds());
        screen.renderer.draw(0, &scene, &screen.view).unwrap();
        assert_eq!(screen.renderer.uploaded > 0, i == 0);
        screen.matches_cpu(&scene, 2);
    }
}
