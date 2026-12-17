# Local development builds

Use the locked workspace and a native Rust toolchain matching the destination. Run `cargo build --locked --release --workspace --all-features` for the shared layout and UI library and `cargo build --locked --release --example calculator` for the example. Use `cargo build --locked --release -p nativyra --no-default-features --example calculator` to omit the GPU implementation. Switching features overwrites the example at the same path.

The calculator links the Rust engine directly. It does not load the layout DLL. For an FFI application, pair the corresponding dynamic library in target/release with include/nativyra.h or the Python wrapper. Match target architecture and ABI. On Windows a C project using MSVC can link the generated .dll.lib import library. Keep the DLL in the trusted application directory. On other platforms configure the host loader appropriately. Test on a clean installation with the intended OS libraries and fonts.

Use `cargo tree --locked --workspace --all-features --format '{p} | {l}'` to inspect declared dependency licenses for the host. The initial Windows metadata review found Apache, MIT, Zlib, Unicode, BSD, ISC and CC0 expressions, including alternative and combined terms. Redistributable packages still need complete license texts, transitive and bundled resource review for each target, dependency advisory checks, signatures and checksums.

These are local builds. Registry publication, installers and a stable SDK are pending.
