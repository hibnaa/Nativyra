# Patched dependencies

## zbus 5.19.0

accesskit reaches Linux screen readers through zbus 5. RUSTSEC-2026-0724 lets a single message from another program end the connection to D-Bus, and only zbus 6.9.0 fixes it, which accesskit, atspi and atspi-common do not accept yet.

This copy of the published crate carries the fix back, in src/message:

- Header fields with an unknown code are skipped, as in https://github.com/z-galaxy/zbus/pull/2251. Values with file descriptors are skipped too, without looking the descriptors up.
- Unknown header flags are ignored.

crates/desktop/tests/dbus.rs sends such messages and fails without the fix. `git log third_party/zbus` shows the change on its own.

Cargo applies patches only to the workspace that declares them. An application that uses Nativyra from another workspace needs the same `[patch.crates-io]` entry.

Remove the copy, the patch entry and the test with its dependency as soon as accesskit_unix depends on zbus 6.9.0 or newer.
