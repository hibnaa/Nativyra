# Native layout ABI preview

Build with `cargo build --locked -p nativyra-ffi`. The library in target/debug is nativyra_ffi.dll, libnativyra_ffi.so or libnativyra_ffi.dylib. See [the public header](include/nativyra.h), [the C and C++ test](tests/abi.c) and [Python wrapper](bindings/python/nativyra.py).

The C calling convention uses fixed-width integers, 32-bit float coordinates, 64-bit double scroll inputs and C-layout structs returned by value. All calls are stateless and usable on any thread. There are no retained pointers, callbacks or ownership transfers. Layout errors return zeroed payloads. Unwinding panics in layout are caught. Process aborts cannot be caught.

- **nativyra_v1_version** returns 1. This is a preview namespace. Stable compatibility has not been declared. Incompatible released changes will require a new namespace.
- **nativyra_v1_grid_cell** takes logical bounds, column and row counts, a nonnegative gap and a zero-based row-major index. It returns a status and cell bounds.
- **nativyra_v1_visible_rows** takes row count, positive fixed row height, vertical offset, viewport height and symmetric overscan in rows. It returns a half-open range. Negative offsets clamp to zero. Zero viewport returns an empty range.
- Status codes are NV_OK (0), NV_INVALID (1), NV_OUT_OF_RANGE (2) and NV_INTERNAL (3). NvRect, NvCell and NvRows occupy 16, 20 and 12 bytes respectively on the tested Windows x64 ABI.

## Python 3.10+

From the repository root after building the native library on Windows, run the following code. Adjust the file name for your OS. Load only a trusted local library.

```python
from bindings.python.nativyra import Layout, Rect

layout = Layout("target/debug/nativyra_ffi.dll")
print(layout.cell(Rect(2, 3, 90, 50), 2, 1, 1, gap=2))
print(layout.visible_rows(1_000_000, 20, 500_001, 100, overscan=2))
```

Run `python -B bindings/python/test_layout.py` for an end-to-end check. The wrapper maps invalid arguments to ValueError and out-of-bounds cells to IndexError.

## C and C++

On Windows x64 with MinGW GCC, run `gcc -std=c11 -Iinclude tests/abi.c target/debug/nativyra_ffi.dll -o target/debug/abi.exe` then execute target/debug/abi.exe. Use g++ with -std=c++17 for the same header from C++. On Linux use `cc -Iinclude tests/abi.c -Ltarget/debug -lnativyra_ffi -o target/debug/abi` and `LD_LIBRARY_PATH=target/debug target/debug/abi`.

Full window, state, event and rendering bindings are pending. Before exporting a UI ABI, test generational handles, invalidation after removal, UI-thread checks, event queues, cancellation and batched updates. Avoid ABI dependencies on Rust struct layout, allocator identity or platform string encodings.
