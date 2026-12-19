#[cfg(target_os = "macos")]
mod mac;
#[cfg(target_os = "macos")]
#[path = "../../src/shortcut.rs"]
mod shortcut;

#[cfg(target_os = "macos")]
fn main() -> Result<(), String> {
    mac::run()
}

#[cfg(not(target_os = "macos"))]
fn main() {
    eprintln!("The GUI currently requires macOS.");
    std::process::exit(1);
}
