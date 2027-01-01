//! Opens addresses in the program that the user chose for them.
use crate::ServiceError;

/// Addresses that a browser or mail program handles. Anything else could
/// start a program, and addresses often come from strangers.
fn allowed(address: &str) -> bool {
    let scheme = address.split_once(':').map_or("", |parts| parts.0);
    let known = ["http", "https", "mailto"];
    known.iter().any(|k| scheme.eq_ignore_ascii_case(k))
        && address.len() <= 2048
        && !address.chars().any(|c| c.is_control() || c.is_whitespace())
}

/// Open an `http`, `https` or `mailto` address. Everything else is refused,
/// so that text from elsewhere cannot start programs or open files. The
/// result only tells whether the system accepted it.
pub fn open_address(address: &str) -> Result<(), ServiceError> {
    if !allowed(address) {
        return Err(ServiceError::Failed("address not allowed".into()));
    }
    open(address)
}

#[cfg(windows)]
#[allow(unsafe_code)]
fn open(address: &str) -> Result<(), ServiceError> {
    use crate::dialog::{Apartment, wide};
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL};
    // Some handlers need COM. A thread in another mode works for the rest.
    let _apartment = Apartment::enter();
    let (verb, address) = (wide("open"), wide(address));
    // SAFETY: both strings end with zero and outlive the call. The other
    // pointers may be null.
    let result = unsafe {
        ShellExecuteW(
            null_mut(),
            verb.as_ptr(),
            address.as_ptr(),
            null(),
            null(),
            SW_SHOWNORMAL,
        )
    };
    // Values up to 32 are errors, all others mean nothing.
    if result as usize > 32 {
        return Ok(());
    }
    let error = std::io::Error::last_os_error();
    Err(ServiceError::Failed(error.to_string()))
}
#[cfg(not(windows))]
fn open(address: &str) -> Result<(), ServiceError> {
    use std::process::{Command, Stdio};
    let program = if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    let child = Command::new(program)
        .arg(address)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    let mut child = child.map_err(|e| ServiceError::Failed(format!("{program}: {e}")))?;
    // It ends soon, and somebody has to ask for its result.
    let wait = std::thread::Builder::new().name("nativyra-open".into());
    let _ = wait.spawn(move || child.wait());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_harmless_addresses_reach_the_system() {
        for good in ["https://example.com/a?b=c#d", "HTTP://x", "mailto:a@b.c"] {
            assert!(allowed(good), "{good}");
        }
        let long = format!("https://{}", "a".repeat(3000));
        for bad in [
            "",
            "example.com",
            "C:\\Windows\\System32\\calc.exe",
            "file:///etc/passwd",
            "javascript:alert(1)",
            "ms-settings:",
            "\\\\server\\share",
            "https://a b",
            "https://a\n",
            " https://a",
            "-https://a",
            long.as_str(),
        ] {
            assert!(!allowed(bad), "{bad}");
            assert!(open_address(bad).is_err());
        }
    }
}
