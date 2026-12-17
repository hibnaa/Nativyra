# Benchmarks

## Headless baseline

Run `cargo run --locked --release --example measure` on an idle desktop. The harness warms each case 50 times, then records 500 monotonic wall-clock samples with nearest-rank percentiles. These are microbenchmarks, excluding native presentation, GPU work, shaping and input. System scheduling can affect the tails.

Windows 11 Pro 10.0.26300 x64, Ryzen 5 5600, Rust 1.100.1 MSVC release, Nativyra 0.1.0-dev.1. Initial run with the engine at e69e201. Times in microseconds.

| Work per sample | p50 | p95 | p99 |
|---|---:|---:|---:|
| Resize 1,000 flex tracks | 5.7 | 8.6 | 32.3 |
| Resize 10,000 flex tracks | 56.5 | 70.4 | 129.5 |
| 1,000 visible-range queries on one million rows | 4.5 | 4.6 | 4.6 |
| CPU 1280×720, 1,000 opaque rounded rectangles | 5753.6 | 6682 | 7703.6 |
| Same retained scene, dirty 32×28 | 8.4 | 8.5 | 9.8 |

Stack extent alternates by one logical pixel to invalidate layout on every iteration. Range queries measure arithmetic only. CPU runs reuse an allocated buffer, paint at scale 1 and do not include window copies. The desktop host currently requests full paints.

Still needed are repeat runs with controlled power settings, native idle and frame time, startup, memory, allocations, GPU counters, application workloads and matched external comparisons. See ROADMAP.md.

## Opaque span optimization

Same harness and host after filling opaque row interiors directly. A regression test compares fractional edges with scalar coverage, including radii below one pixel.

| Work per sample | p50 µs | p95 µs | p99 µs |
|---|---:|---:|---:|
| CPU full | 1728.8 | 2008.6 | 2543.4 |
| CPU dirty | 4.2 | 4.2 | 6.5 |

This comparison covers one synthetic workload. It cannot predict frame time for text-heavy or translucent applications.

## Idle desktop sample

Windows host as above, RTX 4060, NVIDIA 621.47. Commit 55e7445, release calculator (9,482,240 bytes), 380×560 logical client area, one fresh process per mode. UI Automation waited for the 7 button, then the process settled for three seconds. Python psutil sampled process cpu_times and memory_info before and after ten seconds without intentional input. The table shows end-of-interval memory and the change in process user plus kernel time.

| Mode | Working set MiB | Private bytes MiB | CPU time ms |
|---|---:|---:|---:|
| --cpu | 22.61 | 4.48 | 0 |
| Automatic | 264.43 | 289.69 | 0 |
| WGPU_BACKEND=dx12 | 158.43 | 451.74 | 0 |
| WGPU_BACKEND=vulkan | 253.99 | 280.02 | 15.625 |

These short observations include platform libraries, driver mappings and accessibility overhead. They cannot attribute bytes to an allocator or measure VRAM. Zero means no observable increase at the available counter resolution. An earlier automatic run recorded 46.875 ms in ten seconds. Repeat with longer intervals, control occlusion and capture allocation traces before choosing a backend policy.
