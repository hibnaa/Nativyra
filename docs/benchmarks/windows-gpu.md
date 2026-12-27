# GPU memory measurements on Windows

Windows 11 x64, RTX 4060, NVIDIA 621.47, Rust 1.100.1 MSVC release. Three fresh calculator processes per mode. Each cell is the median in MiB. A dash means the counter was unavailable. See [method and controls](../../BENCHMARKS.md#gpu-startup-attribution).

The device controls create native devices without the framework. Their process deltas include API loaders, OS services and drivers. The wgpu DX12 allocator reports include block slack. The last column is the requested atlas plus vertex bytes. These views overlap. Vulkan reports no allocator data. The dedicated and shared counters are WDDM process usage, with residency subject to driver policy.

## 7a7b151 with startup probes

| Mode | Stage | Working set | Private | Dedicated | Shared | GPU committed | Allocated | Reserved | Scene GPU |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| native-dx12 | start | 22.04 | 11.93 | – | – | – | – | – | 0.00 |
| native-dx12 | device | 63.48 | 71.09 | 8.45 | 7.39 | 15.83 | – | – | 0.00 |
| native-vulkan | start | 28.54 | 17.10 | – | – | – | – | – | 0.00 |
| native-vulkan | adapter | 51.31 | 34.45 | 0.02 | 0.27 | 0.35 | – | – | 0.00 |
| native-vulkan | device | 68.67 | 55.62 | 4.71 | 11.37 | 16.15 | – | – | 0.00 |
| dx12 | window | 17.45 | 2.85 | – | – | – | – | – | 0.00 |
| dx12 | instance | 20.58 | 3.55 | – | – | – | – | – | 0.00 |
| dx12 | adapter | 60.18 | 62.68 | 8.45 | 7.39 | 15.83 | – | – | 0.00 |
| dx12 | device | 147.04 | 436.79 | 300.90 | 87.32 | 388.22 | 0.69 | 320.00 | 0.00 |
| dx12 | pipeline | 147.76 | 437.12 | 300.90 | 87.32 | 388.22 | 0.69 | 320.00 | 0.00 |
| dx12 | surface | 151.23 | 437.74 | 303.72 | 87.32 | 391.04 | 0.69 | 320.00 | 0.00 |
| dx12 | present | 157.08 | 442.57 | 303.79 | 90.86 | 394.66 | 0.88 | 320.00 | 0.14 |
| vulkan | window | 17.45 | 2.85 | – | – | – | – | – | 0.00 |
| vulkan | instance | 42.30 | 23.65 | 0.02 | 0.27 | 0.35 | – | – | 0.00 |
| vulkan | adapter | 45.99 | 26.12 | 0.02 | 0.27 | 0.35 | – | – | 0.00 |
| vulkan | device | 195.68 | 188.91 | 14.99 | 139.87 | 154.92 | – | – | 0.00 |
| vulkan | pipeline | 196.22 | 189.48 | 14.99 | 139.87 | 154.92 | – | – | 0.00 |
| vulkan | surface | 248.09 | 265.50 | 33.45 | 163.20 | 196.71 | – | – | 0.00 |
| vulkan | present | 253.22 | 269.09 | 33.46 | 165.73 | 199.26 | – | – | 0.14 |
| auto | window | 17.45 | 2.86 | – | – | – | – | – | 0.00 |
| auto | instance | 53.14 | 37.25 | 2.34 | 3.39 | 5.79 | – | – | 0.00 |
| auto | adapter | 68.56 | 61.52 | 2.34 | 3.39 | 5.79 | – | – | 0.00 |
| auto | device | 210.60 | 207.98 | 17.29 | 142.00 | 159.35 | – | – | 0.00 |
| auto | pipeline | 211.17 | 208.54 | 17.29 | 142.00 | 159.35 | – | – | 0.00 |
| auto | surface | 258.50 | 274.16 | 35.76 | 165.32 | 201.14 | – | – | 0.00 |
| auto | present | 263.41 | 277.95 | 35.77 | 167.86 | 203.69 | – | – | 0.14 |

## 270fc4d with startup probes

| Mode | Stage | Working set | Private | Dedicated | Shared | GPU committed | Allocated | Reserved | Scene GPU |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| native-dx12 | start | 21.96 | 11.83 | – | – | – | – | – | 0.00 |
| native-dx12 | device | 63.51 | 69.71 | 8.45 | 7.39 | 15.83 | – | – | 0.00 |
| native-vulkan | start | 28.43 | 16.96 | – | – | – | – | – | 0.00 |
| native-vulkan | adapter | 51.22 | 34.31 | 0.02 | 0.27 | 0.35 | – | – | 0.00 |
| native-vulkan | device | 68.57 | 56.31 | 4.71 | 11.37 | 16.15 | – | – | 0.00 |
| dx12 | window | 17.53 | 2.86 | – | – | – | – | – | 0.00 |
| dx12 | instance | 20.66 | 3.57 | – | – | – | – | – | 0.00 |
| dx12 | adapter | 60.34 | 62.27 | 8.45 | 7.39 | 15.83 | – | – | 0.00 |
| dx12 | device | 87.25 | 128.82 | 52.78 | 27.32 | 80.11 | 0.69 | 12.00 | 0.00 |
| dx12 | pipeline | 88.05 | 129.15 | 52.78 | 27.32 | 80.11 | 0.69 | 12.00 | 0.00 |
| dx12 | surface | 91.47 | 129.95 | 55.60 | 27.32 | 82.93 | 0.69 | 12.00 | 0.00 |
| dx12 | present | 97.30 | 134.89 | 55.68 | 30.86 | 86.54 | 0.88 | 12.00 | 0.14 |
| vulkan | window | 17.53 | 2.86 | – | – | – | – | – | 0.00 |
| vulkan | instance | 42.38 | 23.73 | 0.02 | 0.27 | 0.35 | – | – | 0.00 |
| vulkan | adapter | 46.08 | 26.20 | 0.02 | 0.27 | 0.35 | – | – | 0.00 |
| vulkan | device | 75.71 | 68.87 | 14.75 | 19.87 | 34.69 | – | – | 0.00 |
| vulkan | pipeline | 76.26 | 69.43 | 14.75 | 19.87 | 34.69 | – | – | 0.00 |
| vulkan | surface | 128.22 | 146.16 | 33.22 | 43.20 | 76.48 | – | – | 0.00 |
| vulkan | present | 133.33 | 149.73 | 33.23 | 45.73 | 79.02 | – | – | 0.14 |
| auto | window | 17.54 | 2.87 | – | – | – | – | – | 0.00 |
| auto | instance | 42.34 | 23.71 | 0.02 | 0.27 | 0.35 | – | – | 0.00 |
| auto | adapter | 46.06 | 26.17 | 0.02 | 0.27 | 0.35 | – | – | 0.00 |
| auto | device | 75.70 | 68.68 | 14.75 | 19.87 | 34.69 | – | – | 0.00 |
| auto | pipeline | 76.26 | 69.25 | 14.75 | 19.87 | 34.69 | – | – | 0.00 |
| auto | surface | 128.23 | 145.73 | 33.22 | 43.20 | 76.48 | – | – | 0.00 |
| auto | present | 133.38 | 149.21 | 33.23 | 45.73 | 79.02 | – | – | 0.14 |

## Idle at 270fc4d

One uninstrumented release process per mode. Windows UI Automation waited for the 7 button, then allowed three seconds for startup before sampling process CPU times across ten seconds without intentional input. Memory is measured at the end in MiB. CPU time combines kernel and user time in milliseconds. Zero indicates no detectable change.

| Mode | Working set | Private | Dedicated | Shared | GPU committed | CPU ms | Elapsed s |
|---|---:|---:|---:|---:|---:|---:|---:|
| cpu | 22.69 | 4.50 | – | – | – | 0.0 | 10.0 |
| auto | 133.95 | 159.50 | 33.23 | 45.70 | 78.99 | 0.0 | 10.0 |
| vulkan | 133.95 | 160.09 | 33.23 | 45.70 | 78.99 | 0.0 | 10.0 |
| dx12 | 98.43 | 145.53 | 55.68 | 30.83 | 86.51 | 0.0 | 10.016 |

## Concurrent font discovery

Windows x64 RTX 4060 release calculator, 10 pairs of fresh launches per mode, alternating which build ran first. Baseline e390f94. Times in ms from process launch request, measured using the --time protocol in BENCHMARKS.md. Each column is a median. The final column takes differences within pairs before computing the median.

| Mode | Window before | Window after | Present before | Present after | Paired present delta |
|---|---:|---:|---:|---:|---:|
| DX12 | 72.5 | 37.7 | 423.1 | 423.8 | -13.8 |
| Vulkan | 69.7 | 35.7 | 518.8 | 485.9 | -17.4 |
| Auto | 84.3 | 38.5 | 538.0 | 494.6 | -29.7 |

Window creation consistently finished earlier. First presentation varied substantially. An earlier unpaired seven-run comparison gave 422.6 → 553.5 ms on DX12, 536.9 → 668.1 ms on Vulkan and 528.3 → 528.6 ms on Auto. Avoid assuming a guaranteed first-frame gain. First text use still waits for unfinished discovery.

One separate paused baseline run per mode showed GPU committed memory (MiB) at pipeline / surface / acquire / submit / present of 80.61 / 83.43 / 83.43 / 87.02 / 87.02 for DX12 and 35.68 / 77.96 / 77.96 / 77.96 / 80.49 for Vulkan. The largest Vulkan increase coincided with surface configuration. These counters cannot isolate swapchain resources from other driver costs.

### Device recovery and atlas churn on Windows

The Windows hardware recovery test destroyed and replaced three devices per backend on one hidden window. DX12 and Vulkan both presented again and passed the separate offscreen CPU pixel comparison. Recreating the backend from offline state honored both CPU and GPU selections. No driver reset or physical sleep was induced.

| Backend | Submission group | Duration | Result |
| --- | ---: | ---: | --- |
| DX12 | 48 | 121.6 s | 4,768 cycles passed allocator checks |
| Vulkan | 48 | 180 s | Failed private memory budget at samples 170, 175 and 180 s |
| Vulkan | 3 | 180.45 s | Passed, last five private samples 136–138 MB and committed 69.5 MB |
| DX12 | 3 | 90.79 s | Passed allocator and Windows limits |

The 48-frame Vulkan run rose from a warmup private peak of 113.4 MB to 343–405 MB in the final three samples. A separate diagnostic run fell from 466 MB to 240 MB. Neither establishes a leak or rules one out. Offscreen submission lacks presentation throttling. Investigate staging and driver allocations with traces before qualifying burst workloads. The short runs included other build activity and partial overlap between paced backends. Repeat in isolation for an hour per configuration before release.

### Vulkan atlas lifetime

Windows x64, RTX 4060, driver 621.47, debug renderer tests. Repeating the 48-frame workload at a294755 failed at 41 s. Private bytes rose from a 104.4 MB warmup peak to 358.7 MB while WDDM committed rose only 2.1 MB.

Separate 65 s Vulkan counter runs sampled after each draw. Peak buffer / texture bytes went from 8,915,104 / 8,413,184 to 4,719,888 / 4,218,880. Peak memory allocation count fell from three to two. Drained samples on both builds showed 525,088 / 24,576 bytes and two allocations. This implicates overlap between consecutive atlas generations and their uploads. The counters cannot attribute the much larger private allocation to a specific driver heap.

The renderer now waits for submitted work before replacing a Vulkan atlas of at least 4 MiB RGBA8. This can increase resize latency. Reuse and smaller outgoing atlases skip this wait. Both workloads retained their original external waits and thresholds. Sequential runs passed device health and final CPU pixel comparison, with 718 samples each and zero budget excursions. Values below are decimal MB in warmup peak / overall peak / last order.

| External wait interval | Duration | Private MB | WDDM committed MB |
| --- | ---: | --- | --- |
| 48 frames | 3600.34 s | 93.25 / 127.05 / 119.37 | 48.97 / 60.53 / 60.53 |
| 3 frames | 3600.59 s | 114.23 / 151.20 / 143.52 | 49.56 / 61.12 / 61.12 |

Both last private samples exceed warmup. These results qualify the one-hour budget on this machine only. Longer runs and driver heap traces are needed to characterize residual growth.

### Vulkan draw latency and driver heap follow-up

Same Windows RTX 4060 and 621.47 driver, debug offscreen test, 48 draws per burst.
The scene sequence is one 1024×1024 image then two identical small frames.
Use NV_SOAK_TRACE=1, NV_SOAK_BURST=1 and RUST_TEST_NOCAPTURE=1 with
tests/windows_soak.py. Timings cover CPU draw through submit, excluding presentation,
the burst drain and sleep. The first 8192 cycles at most contribute timings.
Wait measures atlas retirement or changed large content. Throttle measures polling
the oldest submission, including calls that return immediately.

A temporary instrumented test build queried VK_EXT_memory_budget on the same
physical device with vkGetPhysicalDeviceMemoryProperties2 after the first drained
burst and every 256 cycles. Heap usage is an estimate and overlaps WDDM counters.
The diagnostic used raw Vulkan access and is excluded from the safe renderer.
All-zero HAL counters in this build were unusable.

| Burst implementation | Duration | Private MB warmup / peak / last | WDDM committed MB warmup / last |
| --- | ---: | --- | --- |
| Original retirement wait, historical | 3600 s | 93.25 / 127.05 / 119.37 | 48.97 / 60.53 |
| Atlas reuse alone, d62d51f | 2627 s, failed | 110.76 / 180.29 / 180.29 | 43.71 / 61.57 |
| Reuse plus three outstanding draws, e72bda0 | 3600.83 s, passed | 109.01 / 124.47 / 116.79 | 42.66 / 42.66 |

The two follow-up processes overlapped for part of the hour. Reuse alone crossed
the 64 MiB private growth limit for three samples. Its two heaps rose from
15.12 / 26.10 MB near warmup to 19.32 / 39.74 MB. The bounded run had 718 WDDM
samples and held both heaps at 15.12 / 25.06 MB after warmup. Shared WDDM usage
matched the second heap. Limiting outstanding work reduced driver allocation
growth on this machine. The remaining 7.78 MB private delta cannot be assigned
to a host allocator or proven to be a leak from these counters. The earlier
29 MB paced result still needs a separate repeat.

Separate 75 s runs with no concurrent soak, milliseconds, p50 / p95 / p99.

| CPU interval | Before, 4256 cycles | Final, 4560 cycles |
| --- | --- | --- |
| Large draw | 0.654 / 1.095 / 1.487 | 0.272 / 0.574 / 0.711 |
| First small draw | 0.268 / 0.376 / 0.590 | 0.271 / 0.381 / 0.559 |
| Second small draw | 0.975 / 1.408 / 1.787 | 0.270 / 0.364 / 0.571 |
| Full wait | 0.547 / 0.925 / 1.158 | One call at 0.370 |
| Oldest submission poll | None | 0.030 / 0.057 / 0.091 |

Originally full waits took 2.556 s of 4.410 s in the second small draw.
The final 13677 oldest-submission polls took 0.439 s combined. Under concurrent
load the bounded hour recorded 5.58 ms p99 for the second small draw and a
32.24 ms maximum poll. These are workload-specific timings, not display latency.
The spare texture expires on its second consecutive miss. Eligible pairs have
a 4–8 MiB large texture and a small texture up to 1 MiB. Changed large images
still trigger synchronization on reuse.
