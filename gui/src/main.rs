#![cfg_attr(windows, windows_subsystem = "windows")]
#[cfg(windows)]
mod windows;
#[cfg(windows)]
fn main() {
    windows::run()
}
#[cfg(target_os = "macos")]
mod mac;

#[cfg(target_os = "macos")]
fn main() -> Result<(), String> {
    mac::run()
}

#[cfg(not(any(windows, target_os = "macos")))]
fn main() {
    eprintln!("The GUI currently requires Windows or macOS.");
    std::process::exit(1);
}

fn icon(size: usize) -> Vec<u8> {
    let mut pixels = vec![0; size * size * 4];
    for y in 0..size {
        for x in 0..size {
            let (u, v) = (x * 36 / size, y * 36 / size);
            let frame = (2..34).contains(&u)
                && (5..27).contains(&v)
                && !((5..31).contains(&u) && (8..24).contains(&v));
            let stand = ((16..20).contains(&u) && (27..30).contains(&v))
                || ((10..26).contains(&u) && (30..33).contains(&v));
            if frame || stand {
                let i = (y * size + x) * 4;
                pixels[i..i + 4].copy_from_slice(if cfg!(windows) {
                    &[47, 166, 236, 255]
                } else {
                    &[0, 0, 0, 255]
                });
            }
        }
    }
    pixels
}
