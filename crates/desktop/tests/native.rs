//! Real windows with simulated system events. Requires a desktop session:
//! `cargo test -p nativyra --test native -- --ignored [scenario]`
#[cfg(windows)]
mod windows;

fn main() {
    #[cfg(windows)]
    if std::env::args().any(|arg| arg == "--ignored") {
        return windows::main();
    }
    println!("native windows: ignored, requires a Windows desktop (pass --ignored)");
}
