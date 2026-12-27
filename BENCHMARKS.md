# Benchmarks

The next section is the newest. The sections after it are older.

## Audit and optimization rounds

Windows 11 Pro 26300, Ryzen 5 5600, RTX 4060 (621.47), 1080p at 240 Hz, 2026-12-27. Three states measured in turns on the same machine: 082bcc0 before the technical audit, 9aa89f0 after its fixes and the second optimization round. Medians. Differences below 10% can be noise.

| Measurement | 082bcc0 | 9aa89f0 | Second round |
|---|---:|---:|---:|
| First correct content in a GPU window, p50 | 495 ms | 481 ms | 308 ms |
| Key to screen on Vulkan, p50 / p99 | 4.51 / 4.71 ms | 4.52 / 4.73 ms | 4.50 / 4.71 ms |
| Scene with 1,600 different labels, p50 | 23.6 ms | 0.266 ms | 0.212 ms |
| Allocations for that scene | 54,535 | 1,621 | 12 |
| CPU painting of 1,000 labels, 1080p | 18.0 ms | 2.66 ms | 1.28 ms |
| Visible idle window, `Auto`: wakeups per second | 245.5 | 227.7 | 227.9 |
| Visible idle window, `Auto`: private memory | 151.6 MiB | 136.6 MiB | 136.9 MiB |
| Minimized window: private memory | 151.1 MiB | 137.8 MiB | 46.3 MiB |
| Minimized window: video memory | 32.4 MiB | 23.1 MiB | 0 |

A visible idle window with `Renderer::Adaptive` had 4.8 MiB private memory and 0.1 wakeups per second. The second round made two things slower: scrolling a virtual list by one row takes 1.8–2.1 instead of 1.5–1.6 µs, and building a tree of 1,000 to 10,000 controls takes 10–13% longer.

Measure again with `python tools/bench/run.py`. The full reports with raw data were removed from the tree and remain in the history: `git show 049f5a6:docs/audits/optimization-round-2/README.md`.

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

Stack extent alternates by one logical pixel to invalidate layout on every iteration. Range queries measure arithmetic only. CPU runs reuse an allocated buffer, paint at scale 1 and do not include window copies. The desktop CPU host now uses damage on age-one buffers.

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

## GPU startup attribution

Windows 11 x64, RTX 4060, driver 621.47, same release calculator, wgpu 27. Median MiB of three fresh processes per case at first present after device polling. Baseline is 7a7b151 plus checkpoints. The optimized build uses MemoryUsage and tries Vulkan alone first on Windows when WGPU_BACKEND is unset. Explicit modes isolate the hint change. No UI Automation client in this measurement.

| Mode | Working set | Private | Dedicated | Shared | GPU committed |
|---|---:|---:|---:|---:|---:|
| Auto before | 263.41 | 277.95 | 35.77 | 167.86 | 203.69 |
| Auto after | 132.26 | 160.31 | 33.23 | 45.70 | 78.99 |
| DX12 before | 157.08 | 442.57 | 303.79 | 90.86 | 394.66 |
| DX12 after | 96.81 | 144.80 | 55.68 | 30.83 | 86.51 |
| Vulkan before | 253.22 | 269.09 | 33.46 | 165.73 | 199.26 |
| Vulkan after | 132.14 | 160.83 | 33.23 | 45.70 | 78.99 |

- Native runtime and driver controls without wgpu. D3D12CreateDevice raised median working set from 21.95 to 63.45 MiB and used 15.83 MiB GPU committed. Vulkan enumeration and a one-queue device went from 28.43 to 68.55 MiB with 16.15 MiB committed. These include loader and OS overhead. Check adapter order on hybrid machines. Different features and queues preclude exact subtraction.
- DX12 at device creation already held 320 MiB in wgpu allocator blocks with 704 KiB live. MemoryUsage reduced the blocks to 12 MiB, matching wgpu-hal 27.0.4 suballocation sizes of 8 + 4 versus 256 + 64 MiB. First present used 896 KiB live in both runs. The remaining device cost includes unreported resources and driver work.
- Vulkan device creation fell from 154.92 to 34.69 MiB committed under the hint. Vulkan exposes no allocator report here. Surface configuration still raised committed memory to 76.45 MiB before any scene upload. Investigate swapchain and driver traces next. DX12 used less RAM but more dedicated GPU memory, so auto keeps Vulkan first with other backends on initialization failure.
- Nativyra requested 146,456 bytes total for the RGBA atlas and vertex buffer in every case. This excludes alignment, pipeline, staging and swapchain. Working set, private bytes, allocator reports and WDDM counts overlap. Never sum them. Results cover startup on one machine, without throughput or leak guarantees.

Run with Python packages psutil, pywin32 and vulkan on an interactive Windows machine with English GPU Process Memory counter names. The optional startup-probe feature and NATIVYRA_PROFILE_STARTUP together pause the drawing thread for stdin synchronization. The script samples after 350 ms and emits CSV bytes with -1 for unavailable counters.

```sh
cargo build --locked --release --example calculator --features nativyra-render/startup-probe
python tests/windows_memory.py target/release/examples/calculator.exe 3
```

## Atlas turnover
The explicit hardware_readback regression records unpadded image uploads. Both RTX 4060 backends queued 4,194,304 bytes, then 192 bytes for the small replacement, then zero for an unchanged draw. Retained texture request fell to 512 × 6 × 4 bytes. This measures requested sizes, excluding staging and driver residency. The previous loop wrote every image on every draw.

The release measure harness alternated two three-byte values across 100 bound labels. Synchronous publish including damage bookkeeping took 1.9 / 3.0 / 3.2 µs at p50 / p95 / p99 on the Windows host. Excludes drawing.

Recycling a one-row step among one million rows in a 720-pixel viewport with 24-pixel rows and three overscan per side took 3.8 / 6.9 / 7.7 µs at p50 / p95 / p99 on the Windows release host. Includes control updates and formatting the incoming row, excludes scene creation and presentation.

Python 3.11 ctypes with the Windows release DLL and ABI.md Go button, 50 warmups and 500 perf_counter_ns samples. Repeated ui.input(Event.CLICK, button) p50 / p95 / p99 was 3.1 / 4.1 / 4.5 µs. ui.paint(120, 50) including allocation and copy was 27.7 / 27.9 / 29.4 µs.

On the release host, inserting a woman-technologist emoji and deleting the grapheme after Istanbul took 0.5 / 0.6 / 0.6 µs at p50 / p95 / p99. Excludes shaping, IME and OS delivery.

The measure harness compared eagerly rasterizing 100 W characters at 80 px then fitting to 600 px against direct fitting. Cached RGBA payloads were 3,339,504 and 21,168 bytes respectively on Windows. Excludes fonts, glyphs, keys and allocator overhead. A subsequent three-run startup check at be84ab7 gave automatic working set 132.33 MiB and GPU committed 78.99 MiB.

Flow wrapping 1,000 weighted tracks across alternating widths of 800 and 801 logical pixels measured 9.3 / 9.6 / 11.8 µs at p50 / p95 / p99 in the Windows release harness.

## Resize and theme turnover

One release calculator per backend on the same machine at c555a43. A UI Automation client toggled the theme after each of 40 alternating resizes. Physical client sizes were 1264×811 and 384×561. Waits were 120 ms after resize and after invocation, plus 500 ms to sample at cycles 1, 5, 10, 15 and 20 and another three seconds before the final check. The initial size was 380×560.

| MiB | Initial working set | Settled working set | GPU committed large | GPU committed small | Settled dedicated / shared |
|---|---:|---:|---:|---:|---:|
| Vulkan | 133.90 | 137.10 | 96.59 | 79.39 | 33.23 / 46.11 |
| DX12 | 98.54 | 103.14 | 98.23 | 87.92 | 55.68 / 32.23 |

GPU committed values at each size repeated across all five checkpoints. Process private memory at the small size grew from 160.77 to 161.18 MiB on Vulkan and 150.41 to 150.62 MiB on DX12. This short run cannot establish leak freedom.

Windows release Lines, 1,000,000 rows from tests/windows_lines.py, 500 ms after the first button was available. Three alternating runs per version. Replacing borrowed string slices with shared text and u32 offsets while adding a search worker reduced median private bytes from 173.69 to 160.89 MiB and working set from 157.83 to 146.53 MiB versus e639bb9. File reading and indexing still happen before showing the window.

Windows x64, .NET 10 release client with release native library. After 1,000 warmups, the median of five new processes was 37.53 ms per 100,000 Send(Input.Click, counter) calls including the activation check. Range 36.49–39.22 ms. No frame rendering in this loop.

Routing a button activation through one parent, including path validation after all three callbacks, measured 0.8 / 1.5 / 1.6 µs at p50 / p95 / p99 on the Windows release host.

Python ctypes, release DLL, same Windows x64 machine. Inserting a woman-technologist grapheme, deleting it and reading back İşlem took 5.9 / 12.5 / 41.2 µs at p50 / p95 / p99 over 500 samples following 50 warmups. Includes UTF-8 copies.

## Final Windows recheck

See [stage-by-stage results and idle sampling](docs/benchmarks/windows-gpu.md) at 270fc4d. Automatic mode reached first present at 133.38 MiB working set, 149.21 MiB private, 33.23 MiB dedicated, 45.73 MiB shared and 79.02 MiB GPU committed. Relative to the instrumented baseline, most GPU savings came from shared memory. Dedicated usage fell from 35.77 to 33.23 MiB in automatic mode and from 303.79 to 55.68 MiB in explicit DX12 mode.

With the same probe build, run `python tests/windows_memory.py target/release/examples/calculator.exe 7 --time` for cumulative nanoseconds from before process creation to receipt of each stderr marker. This skips native controls, memory samples, stdin waits and the final GPU poll. The present marker measures return from presentation, not scanout. OS and driver caches may be warm. Memory mode now samples after acquisition and submission too. These are process counters, not individual driver allocations.

### Atlas memory soak

Build the renderer test executable with `cargo test -p nativyra-render --all-features --lib --no-run`. On Windows use `python tests/windows_soak.py PATH_TO_TEST_EXE vulkan 3600` and repeat with dx12. Requires the same PDH and psutil setup as windows_memory.py. Keep CSV output. Use an idle machine with working GPU Process Memory counters. The first 30 seconds establish peak private and committed bytes since uploads and idle intervals differ substantially. Three consecutive samples over those peaks by 64 MiB private or 128 MiB committed fail the run. These are regression budgets, not proof of leak freedom.

Each batch drains 16 large/small/small cycles before checking atlas shrink and device health. Where allocator reports exist, live and reserved growth above 8 and 128 MiB from the first drained batch fails immediately. The final frame is checked against CPU pixels. For backends with allocator reports, standalone `cargo test -p nativyra-render --all-features hardware_soak -- --ignored` defaults to one hour. Hardware tests are manual.

By default the offscreen test waits for completion every three frames to bound submissions without a swapchain. Set NV_SOAK_BURST=1 to retain the 48-frame submission stress case. Run both modes separately. The 48 frames describe the external test cadence. The renderer may also wait when replacing a large Vulkan atlas. See [Windows results](docs/benchmarks/windows-gpu.md#vulkan-atlas-lifetime).

For separate diagnostics build with `cargo test -p nativyra-render --all-features --features wgpu/counters --lib --no-run`. Set NV_SOAK_TRACE=1 and add --nocapture to the test executable arguments to see cumulative post-draw peaks and post-drain snapshots (buffer bytes, texture bytes, memory allocation count). Use the Windows monitor for qualification. Its default invocation captures test output.
