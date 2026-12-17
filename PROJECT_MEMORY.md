# Project memory

Initial repository contained an Apache-2.0 license, Cargo ignore rules and a short description. Decisions and risks are in ARCHITECTURE.md. See ROADMAP.md for delivery gates. The initial development host is Windows x86-64 MSVC with Rust 1.100.1. No prior tests or performance baseline existed.

Foundation built on Windows MSVC. Five unit tests passed for DPI, scheduling, constrained stacks, nested grids and fixed-row range math. No row recycling yet.

CPU scene, dirty-region paint and optional COSMIC Text labels passed pixel, clipping and system font cache tests on Windows. Labels are single-line. Font discovery is synchronous. Bitmap budget excludes live scene references and internal font data.

First native CI matrix passed at 0f6c27f. Added optional wgpu 27 backend. Windows RTX 4060 Vulkan driver 621.47 passed explicit 64x32 RGBA hardware readback vs CPU with tolerance 2 per channel. Atlas contents are uploaded each frame. Device loss and non-Vulkan adapters still need qualification.

Retained label/button controls own stable append-only indices per Ui. Focus, disabled and activation routes plus AccessKit semantics passed headless tests. No dynamic deletion, nested propagation or native screen reader validation yet.

Desktop host uses winit Wait, AccessKit event proxy and softbuffer with optional GPU. Windows build and headless tests passed. Window smoke checks follow with the calculator. No multi-window driver yet.

Calculator uses checked decimal operations and live result semantics. Windows UI Automation invoked 7 × 6 and read 42 in debug with CPU forced and with default GPU, twice. Twelve automatic Rust tests passed. Long labels reshape to fit. CI at f2138e0 passed all three desktop runners.
