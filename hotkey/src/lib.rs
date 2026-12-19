//! Shared shortcut translation and blocking listener for monctl frontends.
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
pub use macos::{parse, run, wait_for_modifiers, DEFAULT};
#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::{run, DEFAULT};

// Give the source computer time to process key-up events before its KVM
// disconnects. A held key cancels the switch instead of forcing it.
#[cfg(any(windows, target_os = "macos", test))]
fn wait_for_release(mut held: impl FnMut() -> bool) -> bool {
    use std::time::{Duration, Instant};
    let start = Instant::now();
    let mut quiet = None;
    while start.elapsed() < Duration::from_secs(5) {
        if released(&mut quiet, start.elapsed(), held()) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    false
}

#[cfg(any(windows, target_os = "macos", test))]
fn released(quiet: &mut Option<std::time::Duration>, now: std::time::Duration, held: bool) -> bool {
    if held {
        *quiet = None;
        return false;
    }
    now - *quiet.get_or_insert(now) >= std::time::Duration::from_millis(60)
}

#[test]
fn requires_uninterrupted_release() {
    let mut quiet = None;
    let mut sample = |ms, held| released(&mut quiet, std::time::Duration::from_millis(ms), held);
    assert!(!sample(0, true));
    assert!(!sample(300, true));
    assert!(!sample(310, false));
    assert!(!sample(360, true));
    assert!(!sample(370, false));
    assert!(!sample(429, false));
    assert!(sample(430, false));
}
