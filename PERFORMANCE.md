# Performance workflow

Start with [BENCHMARKS.md](BENCHMARKS.md). Keep CPU scene generation, raster time, GPU submission, presentation and end-to-end input latency separate. Compare identical builds, scale, window dimensions, display refresh, font set, power plan, driver and workloads. Report sample count and tails along with any exclusions.

The desktop event loop waits for input and coalesces redraw requests. Resizing invalidates layout. Widget activation updates retained controls. The host sends only damaged areas to CPU windows and draws whole frames on the GPU. Scene::paint supports partial damage for hosts with a persistent buffer. GPU draw calls batch the current display list and upload only new images into an atlas whose pages keep images in place. Desktop CPU rendering reuses the previous buffer with up to four damage rectangles. After a scene that the GPU cannot draw, the CPU paints the window and hardware is tried again after 30 seconds, sooner after a resize and later when it keeps failing.

Startup measurements in BENCHMARKS.md distinguish native device controls, allocator blocks and scene resources. Next measurements should separate cold and warm font discovery, shader compilation, resident memory after idle, device memory and repeated window teardown. Use the same content and interaction script for comparisons. No comparative performance claims are established.
