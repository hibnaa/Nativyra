# Local development builds

Use the locked workspace and a native Rust toolchain matching the destination. Run `cargo build --locked --release --workspace --all-features` for the shared layout and UI library and `cargo build --locked --release --example calculator` for the example. Use `cargo build --locked --release -p nativyra --no-default-features --example calculator` to omit the GPU implementation. Switching features overwrites the example at the same path.

The calculator links the Rust engine directly. It does not load the layout DLL. For an FFI application, pair the corresponding dynamic library in target/release with include/nativyra.h or the Python wrapper. Match target architecture and ABI. On Windows a C project using MSVC can link the generated .dll.lib import library. Keep the DLL in the trusted application directory. On other platforms configure the host loader appropriately. Test on a clean installation with the intended OS libraries and fonts.

Use `cargo tree --locked --workspace --all-features --format '{p} | {l}'` to inspect declared dependency licenses for the host. The initial Windows metadata review found Apache, MIT, Zlib, Unicode, BSD, ISC and CC0 expressions, including alternative and combined terms. Redistributable packages still need complete license texts, transitive and bundled resource review for each target, dependency advisory checks, signatures and checksums.

These are local builds. Registry publication, installers and a stable SDK are pending.

## Windows x64 preview archive

Run `python -B tools/package_windows.py` with Python 3.11+, a Windows x64 MSVC Rust host and .NET 10 SDK. The script builds with the `dist` profile (fat LTO, one codegen unit) and a static C runtime, so the binaries start on a machine without the Visual C++ redistributable. It fails if a binary still imports VCRUNTIME140.dll. A cold build takes several minutes.

The archive has the DLL, Rust examples, a separate CPU-only calculator, the managed library, headers, foreign client sources and documentation. THIRD-PARTY-LICENSES.txt lists every linked crate with the complete license texts from its published source. Crates that publish no text are marked there and need manual review before distribution. Each archive has a SHA256SUMS manifest and a separate .zip.sha256 digest under target. The script checks the archive and runs input, editing and pixel checks from a temporary extraction before replacing the output.

Other applications can use the same settings with `cargo build --locked --profile dist` and `RUSTFLAGS="-C target-feature=+crt-static"`. An ordinary release build needs the Visual C++ runtime.

The ZIP uses sorted entries and fixed timestamps. Compiler outputs can still vary between toolchains and paths. Treat this as an unsigned local preview. The license inventory does not replace a full redistribution audit. No registry or public release is created. The Windows job exercises packaging on manual Native workflow runs.
