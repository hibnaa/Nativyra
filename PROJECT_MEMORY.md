# Project memory

Initial repository contained an Apache-2.0 license, Cargo ignore rules and a short description. Decisions and risks are in ARCHITECTURE.md. See ROADMAP.md for delivery gates. The initial development host is Windows x86-64 MSVC with Rust 1.100.1. No prior tests or performance baseline existed.

Foundation built on Windows MSVC. Five unit tests passed for DPI, scheduling, constrained stacks, nested grids and fixed-row range math. No row recycling yet.

CPU scene, dirty-region paint and optional COSMIC Text labels passed pixel, clipping and system font cache tests on Windows. Labels are single-line. Font discovery is synchronous. Bitmap budget excludes live scene references and internal font data.
