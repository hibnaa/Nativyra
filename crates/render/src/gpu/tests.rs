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

/// Hardware only, as in production, unless a software rasterizer such as WARP
/// or llvmpipe is explicitly requested for machines without a GPU.
fn adapter() -> Adapter {
    let instance = native_instance(Backends::from_env().unwrap_or_else(Backends::all)).unwrap();
    let adapter = if std::env::var_os("NATIVYRA_TEST_SOFTWARE_ADAPTER").is_some_and(|v| v == "1") {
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
}
impl Offscreen {
    fn new(width: u32, height: u32) -> Self {
        let format = TextureFormat::Rgba8Unorm;
        let renderer = Renderer::new(adapter(), format, false).unwrap();
        let target = renderer.device.create_texture(&TextureDescriptor {
            label: None,
            size: Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format,
            usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = target.create_view(&Default::default());
        Self {
            renderer,
            target,
            view,
        }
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
    renderer.draw(&large, view).unwrap();
    assert_eq!(renderer.uploaded, 4 * 1024 * 1024);
    renderer.draw(&scene, view).unwrap();
    assert_eq!(renderer.atlas.as_ref().unwrap().0.height(), 6);
    assert_eq!(renderer.uploaded, 192);
    renderer.draw(&scene, view).unwrap();
    assert_eq!(renderer.uploaded, 0);
    renderer.draw(&large, view).unwrap();
    renderer.draw(&scene, view).unwrap();
    for cycle in 0..4 {
        renderer.retirement = None;
        renderer.draw(&large, view).unwrap();
        if renderer.vulkan {
            assert_eq!(
                renderer.uploaded,
                if cycle == 0 { 4 * 1024 * 1024 } else { 0 }
            );
        }
        renderer.draw(&scene, view).unwrap();
        if renderer.vulkan {
            assert!(renderer.retirement.is_none());
            assert_eq!(renderer.uploaded, 0);
            assert!(renderer.spare.is_some());
            assert!(renderer.pending.len() <= 3);
        } else {
            assert_eq!(renderer.atlas.as_ref().unwrap().0.height(), 1024);
        }
    }
    renderer.draw(&scene, view).unwrap();
    assert_eq!(renderer.atlas.as_ref().unwrap().0.height(), 6);
    if renderer.vulkan {
        assert_eq!(renderer.uploaded, 0);
        renderer.draw(&scene, view).unwrap();
        assert!(renderer.spare.is_none());
        assert!(renderer.retirement.is_some());
        renderer.draw(&large, view).unwrap();
        renderer.draw(&scene, view).unwrap();
        let mut changed = Scene::new(64, 32, 0);
        changed.blit(
            0.,
            0.,
            Arc::new(Image::new(1024, 1024, vec![rgb(1); 1024 * 1024]).unwrap()),
            changed.bounds(),
        );
        renderer.retirement = None;
        renderer.draw(&changed, view).unwrap();
        assert_eq!(renderer.uploaded, 4 * 1024 * 1024);
        assert!(renderer.retirement.is_some());
        renderer.draw(&scene, view).unwrap();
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
                    renderer.draw(frame, view).unwrap();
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
    screen.matches_cpu(&scene, 2);
}
