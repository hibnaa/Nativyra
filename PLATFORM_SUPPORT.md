# Support and evidence

Development preview. A passing build or headless test does not qualify a graphical desktop.

| Target | Evidence | Remaining qualification |
|---|---|---|
| Windows 11 Pro x64 MSVC | Local debug and release calculator on CPU and default GPU, Windows UI Automation action and result queries, offscreen Vulkan and D3D12 readback on RTX 4060, system font raster, C/C++ and Python UI and layout calls, million-line navigation and search | Screen readers, mixed monitors, driver recovery, long idle and leak runs |
| ARM64 Windows | Hosted build, tests and WARP pixel tests | Hardware GPU, native window |
| Windows 10 | No run | Full validation |
| Linux x64 and ARM64 | Hosted build, tests, lavapipe pixel tests and a calculator window on Xvfb with GPU and CPU drawing | Real desktop sessions, hardware GPU, AT-SPI. Dialogs and tray are not implemented |
| macOS | GitHub Actions desktop build and headless tests tracked per commit | Native window events, Metal, VoiceOver and x64. Dialogs and tray are not implemented |
| Android and iOS | No host yet | Lifecycle, surface and input integration |

To check graphics on another Windows computer, build a zip with `python tools/bench/portable.py`. It needs no Rust there and writes results.txt.

The Windows native test starts and closes three windows sequentially. A real screen reader, keyboard-only user testing and high-contrast OS integration are separate checks. Hosted CI uses software adapters instead of a hardware GPU, and none on macOS. Use the hardware command in README.md for that gate.

| Language | Current API |
|---|---|
| Rust | Everything |
| C | Layout, form controls, menus, dialogs, events, editing and CPU frames via fixed-width public header |
| C++ | The same as C through a noncopyable C++17 wrapper with scoped destruction |
| Python | The same as C through typed ctypes and a context manager |
| C# / .NET 10 | The same as C with an IDisposable context, typed widget IDs and Span-based CPU rendering |
| JavaScript / TypeScript, Go, Java / Kotlin | No bindings yet |

All packages are private development builds. See [ABI.md](ABI.md) and [ROADMAP.md](ROADMAP.md).
