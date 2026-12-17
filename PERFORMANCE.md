# Performance workflow

Start with [BENCHMARKS.md](BENCHMARKS.md). Keep CPU scene generation, raster time, GPU submission, presentation and end-to-end input latency separate. Compare identical builds, scale, window dimensions, display refresh, font set, power plan, driver and workloads. Report sample count and tails along with any exclusions.

The desktop event loop waits for input and coalesces redraw requests. Resizing invalidates layout. Widget activation updates retained controls. The current host generates the full scene for each requested paint. Scene::paint supports partial damage for hosts with a persistent buffer. GPU draw calls batch the current display list and re-upload images into a shelf-packed atlas. The current atlas limit is the smaller of 4096 and the device texture dimension. An unsupported scene can trigger software fallback for the rest of that window's lifetime.

Next measurements should separate cold and warm font discovery, shader compilation, resident memory after idle, device memory and repeated window teardown. Use the same content and interaction script for comparisons. No comparative performance claims are established.
