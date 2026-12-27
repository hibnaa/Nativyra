# Security

This is an experimental native library. Do not include secrets, personal documents or private crash dumps in issues. Report exploitable bugs privately to the repository owner through GitHub private vulnerability reporting if enabled.

## Trust boundaries

The UI thread owns window and application state. UI calls require same-thread handles. UTF-8 input and CPU output use synchronous borrowed buffers under the contracts in ABI.md. Native code cannot validate arbitrary pointer provenance or actual allocation size. Foreign code must load a trusted library and use the declared calling convention. No application telemetry or remote content loading is implemented.

System fonts are discovered on the local host. Only pass trusted text and images to this preview. Label byte length, physical size and image dimensions are bounded during label generation. Some font-engine allocations, application scene sizes and OS buffer allocations are outside those budgets. Panics from application code and device driver faults have no general recovery guarantee.

## Patched dependency

Linux builds reach screen readers through zbus 5.19.0. RUSTSEC-2026-0724 let another program on the local D-Bus end an application's connection to the bus. This workspace builds a copy with the fix carried back, see [third_party](third_party/README.md). Applications that use Nativyra from another Cargo workspace need the same patch entry.

## Before distribution

Audit the locked dependency graph and target-specific license texts, test malformed input and resource exhaustion, exercise device and window teardown, fuzz geometry and future parsers, and run memory safety tests on the FFI boundary. Document known issues and affected versions before a stable tag.
