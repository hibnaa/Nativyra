# Nativyra

Nativyra is an experimental native UI framework in Rust. Its retained controls, layout engine, input routing and display list run without a browser. The first working application is a desktop calculator. This is a development preview with a [limited support matrix](PLATFORM_SUPPORT.md).

## Run the calculator

Use a current stable Rust toolchain with a native linker. On Windows install the MSVC C++ build tools and Windows SDK. Linux desktop builds need the native Wayland, X11 and keyboard development packages listed in [CI](.github/workflows/native.yml).

```sh
cargo run --locked --release --example calculator
```

Pass `-- --cpu` to request software presentation. For a build that omits the GPU dependency use `cargo run --locked -p nativyra --no-default-features --release --example calculator`.

Use the numeric keys, decimal point or comma, arithmetic operators and Enter. Backspace deletes a digit and Escape clears. Tab moves focus and Space activates the focused control. The top-left button cycles through dark, light and high-contrast palettes. Arithmetic is immediate, with percent dividing the current entry by 100.

## Build an application

- [Rust guide and counter example](docs/RUST.md) and [calculator source](crates/desktop/examples/calculator.rs)
- [Packaging and local deployment](docs/PACKAGING.md) and [changelog](CHANGELOG.md)
- [C, C++ and Python layout and UI calls](ABI.md)
- [Architecture](ARCHITECTURE.md), [milestones](ROADMAP.md) and [project memory](PROJECT_MEMORY.md)
- [Measurements](BENCHMARKS.md), [profiling scope](PERFORMANCE.md), [security](SECURITY.md) and [contributing](CONTRIBUTING.md)

| Package | Purpose |
|---|---|
| nativyra-core | Logical geometry, DPI conversion and frame requests |
| nativyra-layout | Constrained stacks, uniform grids and visible ranges |
| nativyra-render | CPU scenes, optional text shaping and optional native GPU backend |
| nativyra-ui | Retained labels and buttons, themes, focus and semantics |
| nativyra | Native desktop loop and presentation |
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

On an interactive Windows desktop with pywinauto installed, build the default calculator then run `python tests/windows_calculator.py target/release/examples/calculator.exe` to verify native button invocation, result text and window shutdown on CPU, GPU and automatic fallback. The third run intentionally requests Metal on Windows.

Licensed under [Apache-2.0](LICENSE). Third-party dependencies retain their own licenses. No stable release is available.
