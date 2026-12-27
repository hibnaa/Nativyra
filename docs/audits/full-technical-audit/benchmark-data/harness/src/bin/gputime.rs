//! Render-pass GPU time from timestamp queries. The renderer keeps its device private, so this
//! REPRODUCES its pipeline: the project's own scene.wgsl, vertex layout, blending and single
//! instanced draw, into an offscreen Bgra8Unorm target. Swapchain and composition are excluded.
use nativyra_audit::stats;
use wgpu::*;

const FRAMES: usize = 200;
fn main() {
    println!("backend,adapter,case,n,w,h,samples,mean_us,p50_us,p95_us,p99_us,min_us,max_us");
    for b in [Backends::VULKAN, Backends::DX12] {
        let instance = Instance::new(&InstanceDescriptor { backends: b, ..Default::default() });
        let Ok(adapter) = pollster::block_on(instance.request_adapter(&Default::default())) else { continue };
        let (device, queue) = pollster::block_on(adapter.request_device(&DeviceDescriptor {
            required_features: Features::TIMESTAMP_QUERY, memory_hints: MemoryHints::MemoryUsage, ..Default::default()
        })).unwrap();
        let shader = device.create_shader_module(ShaderModuleDescriptor { label: None,
            source: ShaderSource::Wgsl(include_str!("../../../../../../../crates/render/src/scene.wgsl").into()) });
        let format = TextureFormat::Bgra8Unorm;
        let pipeline = device.create_render_pipeline(&RenderPipelineDescriptor {
            label: None, layout: None,
            vertex: VertexState { module: &shader, entry_point: Some("vertex"), compilation_options: Default::default(),
                buffers: &[VertexBufferLayout { array_stride: 72, step_mode: VertexStepMode::Instance,
                    attributes: &vertex_attr_array![0=>Float32x4,1=>Float32x4,2=>Float32x4,3=>Float32x4,4=>Float32x2] }] },
            primitive: Default::default(), depth_stencil: None, multisample: Default::default(),
            fragment: Some(FragmentState { module: &shader, entry_point: Some("fragment"), compilation_options: Default::default(),
                targets: &[Some(ColorTargetState { format, blend: Some(BlendState::ALPHA_BLENDING), write_mask: ColorWrites::ALL })] }),
            multiview: None, cache: None });
        let tex = |w, h, format, usage| device.create_texture(&TextureDescriptor { label: None,
            size: Extent3d { width: w, height: h, depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: 1,
            dimension: TextureDimension::D2, format, usage, view_formats: &[] });
        let atlas = tex(512, 4096, TextureFormat::Rgba8Unorm, TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST);
        let group = device.create_bind_group(&BindGroupDescriptor { label: None, layout: &pipeline.get_bind_group_layout(0),
            entries: &[BindGroupEntry { binding: 0, resource: BindingResource::TextureView(&atlas.create_view(&Default::default())) }] });
        let queries = device.create_query_set(&QuerySetDescriptor { label: None, ty: QueryType::Timestamp, count: 2 });
        let resolve = device.create_buffer(&BufferDescriptor { label: None, size: 256, usage: BufferUsages::QUERY_RESOLVE | BufferUsages::COPY_SRC, mapped_at_creation: false });
        let read = device.create_buffer(&BufferDescriptor { label: None, size: 256, usage: BufferUsages::MAP_READ | BufferUsages::COPY_DST, mapped_at_creation: false });
        for (w, h) in [(1280u32, 720u32), (1920, 1080), (2560, 1440), (3840, 2160)] {
            let view = tex(w, h, format, TextureUsages::RENDER_ATTACHMENT).create_view(&Default::default());
            for (case, n) in [("buttons", 200usize), ("text_quads", 800), ("small_quads", 10_000), ("small_quads", 100_000), ("overdraw", 1), ("overdraw", 10), ("overdraw", 50)] {
                if (case, n) == ("small_quads", 100_000) && h != 1080 { continue }
                let (fw, fh) = (w as f32, h as f32);
                let data: Vec<[f32; 18]> = (0..n).map(|i| {
                    let (rw, rh, radius, alpha, image) = match case {
                        "overdraw" => (fw, fh, 0., 0.05, 0.), "text_quads" => (130., 19., 0., 1., 1.),
                        "buttons" => (146., 26., 13., 1., 0.), _ => (14., 14., 4., 1., 0.) };
                    let cols = (fw / rw).max(1.) as usize;
                    let (x, y) = if case == "overdraw" { (0., 0.) } else { ((i % cols) as f32 * rw, (i / cols) as f32 * rh % (fh - rh)) };
                    [x, y, rw, rh, x, y, rw, rh, 0.4, 0.5, 0.6, alpha, radius, (i % 3) as f32 * 130., (i % 200) as f32 * 19., image, fw, fh]
                }).collect();
                let buffer = device.create_buffer(&BufferDescriptor { label: None, size: (n * 72) as u64, usage: BufferUsages::VERTEX | BufferUsages::COPY_DST, mapped_at_creation: false });
                queue.write_buffer(&buffer, 0, bytemuck::cast_slice(&data));
                let mut v = Vec::new();
                for i in 0..FRAMES + 60 {
                    let mut enc = device.create_command_encoder(&Default::default());
                    {
                        let mut pass = enc.begin_render_pass(&RenderPassDescriptor {
                            color_attachments: &[Some(RenderPassColorAttachment { view: &view, depth_slice: None, resolve_target: None,
                                ops: Operations { load: LoadOp::Clear(Color::BLACK), store: StoreOp::Store } })],
                            timestamp_writes: Some(RenderPassTimestampWrites { query_set: &queries, beginning_of_pass_write_index: Some(0), end_of_pass_write_index: Some(1) }),
                            ..Default::default() });
                        pass.set_pipeline(&pipeline);
                        pass.set_bind_group(0, &group, &[]);
                        pass.set_vertex_buffer(0, buffer.slice(..));
                        pass.draw(0..6, 0..n as u32);
                    }
                    enc.resolve_query_set(&queries, 0..2, &resolve, 0);
                    enc.copy_buffer_to_buffer(&resolve, 0, &read, 0, 16);
                    queue.submit([enc.finish()]);
                    read.slice(..16).map_async(MapMode::Read, |r| r.unwrap());
                    device.poll(PollType::wait_indefinitely()).unwrap();
                    {
                        let m = read.slice(..16).get_mapped_range();
                        let t: &[u64] = bytemuck::cast_slice(&m);
                        if i >= 60 { v.push((t[1].saturating_sub(t[0]) as f64 * queue.get_timestamp_period() as f64) as u64) }
                    }
                    read.unmap();
                }
                let s = stats(v);
                let u = |x: u64| x as f64 / 1000.;
                println!("{b:?},{},{case},{n},{w},{h},{},{:.1},{:.1},{:.1},{:.1},{:.1},{:.1}", adapter.get_info().name, s.n, s.mean / 1000., u(s.p50), u(s.p95), u(s.p99), u(s.min), u(s.max));
            }
        }
    }
}
