//! Libraries that winit loads on first use. It panics without them, so they
//! are looked up before there is an event loop.
#![allow(unsafe_code)]
use std::ffi::{CStr, c_char, c_int, c_void};

#[link(name = "dl")]
unsafe extern "C" {
    fn dlopen(name: *const c_char, flags: c_int) -> *mut c_void;
}
const RTLD_LAZY: c_int = 1;

fn present(names: [&CStr; 2]) -> bool {
    names.iter().any(|name| {
        // SAFETY: the name ends with zero. The library is one that winit is
        // about to load anyway, and it stays loaded.
        !unsafe { dlopen(name.as_ptr(), RTLD_LAZY) }.is_null()
    })
}

/// What keeps windows from opening on this Linux system, if anything.
pub fn missing_library() -> Option<&'static str> {
    if !present([c"libxkbcommon.so.0", c"libxkbcommon.so"]) {
        return Some(
            "libxkbcommon is missing. Install libxkbcommon0 on Debian and Ubuntu, \
             or libxkbcommon on other distributions",
        );
    }
    let set = |name| std::env::var_os(name).is_some_and(|value| !value.is_empty());
    // The same choice as in winit.
    let wayland = set("WAYLAND_DISPLAY") || set("WAYLAND_SOCKET");
    if !wayland && set("DISPLAY") && !present([c"libxkbcommon-x11.so.0", c"libxkbcommon-x11.so"]) {
        return Some(
            "libxkbcommon-x11 is missing, which X11 needs. Install libxkbcommon-x11-0 on \
             Debian and Ubuntu, or libxkbcommon-x11 on other distributions, or use a Wayland \
             session",
        );
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn finds_the_c_library_and_nothing_else() {
        assert!(present([c"libnativyra-missing.so", c"libc.so.6"]));
        assert!(!present([
            c"libnativyra-missing.so",
            c"libnativyra-missing.so.0"
        ]));
    }
}
