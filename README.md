# Nativyra

Nativyra is an experimental native UI framework in Rust. Its retained controls, layout engine, input routing and display list run without a browser. The first working application is a desktop calculator. This is a development preview with a [limited support matrix](PLATFORM_SUPPORT.md).

## Run the calculator

Use a current stable Rust toolchain with a native linker. On Windows install the MSVC C++ build tools and Windows SDK. Linux desktop builds need the native Wayland, X11 and keyboard development packages listed in [CI](.github/workflows/native.yml).

```sh
cargo run --locked --release --example calculator
```

Pass `-- --cpu` to request software presentation. For a build that omits the GPU dependency use `cargo run --locked -p nativyra --no-default-features --release --example calculator`.

Use the numeric keys, decimal point or comma, arithmetic operators and Enter. Backspace deletes a digit and Escape clears. Tab moves focus and Space activates the focused control. The top-left button cycles through dark, light and high-contrast palettes. Arithmetic is immediate, with percent dividing the current entry by 100.

## Start your own program

```sh
python tools/new_app.py data-grid ../my-app
```

[Eight templates](templates/README.md) are complete programs to begin with. `cargo run --features inspector` adds an inspector that opens with Ctrl+Shift+I. `python tools/bench/run.py` measures performance and compares it with an earlier result.

## Browse a UTF-8 text file

```sh
cargo run --locked --release --example lines -- README.md
```

Scroll with the wheel or Page keys. Tab into the search field and press Enter to find the first match. See the [Rust guide](docs/RUST.md) for limits on file size, text input and recycling.

## Build an application

- [Rust guide and counter example](docs/RUST.md) and [calculator source](crates/desktop/examples/calculator.rs)
- [Packaging and local deployment](docs/PACKAGING.md) and [changelog](CHANGELOG.md)
- [C, C++, Python and .NET layout and UI calls](ABI.md)
- [Architecture](ARCHITECTURE.md), [milestones](ROADMAP.md) and [project memory](PROJECT_MEMORY.md)
- [Measurements](BENCHMARKS.md), [profiling scope](PERFORMANCE.md), [security](SECURITY.md) and [contributing](CONTRIBUTING.md)

| Package | Purpose |
|---|---|
| nativyra-core | Logical geometry, DPI conversion and frame requests |
| nativyra-layout | Retained layout tree with rows, columns, grids and stacks, wrapping flow and visible ranges |
| nativyra-render | CPU scenes, optional text shaping and optional native GPU backend |
| nativyra-ui | Controls, forms, text inputs, menus, dialogs, tables, signals, virtual lists, focus and semantics |
| nativyra-platform | Dialogs, notification area, preferences and session handling of the operating system |
| nativyra | Native windows, events, services and presentation |
| nativyra-ffi | Preview shared library for layout and host-driven UI |

## Verify

```sh
cargo fmt --all --check
cargo clippy --locked --workspace --all-targets --all-features -- -D warnings
cargo test --locked --workspace --all-targets --all-features
cargo test --locked -p nativyra-render --no-default-features
cargo build --locked -p nativyra-ffi
python -B bindings/python/test_layout.py
```

Run `cargo test --locked -p nativyra-render --all-features hardware_readback -- --ignored --nocapture` on a hardware GPU. It compares rendered pixels against the CPU path. The optional WGPU_BACKEND environment variable selects a backend such as dx12 or vulkan for both the test and desktop app.

On an interactive Windows desktop with pywinauto installed, build the default calculator then run `python tests/windows_calculator.py target/release/examples/calculator.exe` to verify native button invocation, result text and window shutdown on CPU, GPU and automatic fallback. The third run intentionally requests Metal on Windows. Build the release lines example and run `python tests/windows_lines.py` for scrolling, editing and resize coverage. See the [Windows memory probe](BENCHMARKS.md#gpu-startup-attribution) and [CMake client tests](ABI.md#c17-scoped-ui).

Licensed under [Apache-2.0](LICENSE). Third-party dependencies retain their own licenses. No stable release is available.
