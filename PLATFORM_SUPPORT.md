# Support and evidence

Development preview. A passing build or headless test does not qualify a graphical desktop.

| Target | Evidence | Remaining qualification |
|---|---|---|
| Windows 11 Pro x64 MSVC | Local debug and release calculator on CPU and default GPU, Windows UI Automation action and result queries, offscreen Vulkan and D3D12 readback on RTX 4060, system font raster, C/C++ and Python UI and layout calls, million-line navigation and search | Screen readers, mixed monitors, driver recovery, long idle and leak runs |
| Windows 10, ARM64 Windows | No local run | Full validation |
| Linux | GitHub Actions desktop build and headless tests tracked per commit | Native Wayland and X11 sessions, GPU and CPU presentation, AT-SPI |
| macOS | GitHub Actions desktop build and headless tests tracked per commit | Native window events, Metal, VoiceOver and both CPU architectures |
| Android and iOS | No host yet | Lifecycle, surface and input integration |

The Windows native test starts and closes three windows sequentially. A real screen reader, keyboard-only user testing and high-contrast OS integration are separate checks. Hosted CI does not require hardware GPU access. Use the hardware command in README.md for that gate.

| Language | Current API |
|---|---|
| Rust | Core, layout, display list, CPU, optional GPU, dynamic groups, labels, buttons, text signals, single-line edits, virtual lists, desktop calculator and Lines |
| C | Layout, UI lifecycle, input and CPU frames via fixed-width public header |
| C++ | C header and noncopyable C++17 UI wrapper with scoped destruction |
| Python | Typed ctypes layout and context-managed UI with input and CPU frames |
| C# / .NET 10 | Layout, IDisposable context, typed widget IDs, event responses and Span-based CPU rendering |
| JavaScript / TypeScript, Go, Java / Kotlin | No bindings yet |

All packages are private development builds. See [ABI.md](ABI.md) and [ROADMAP.md](ROADMAP.md).
