//! Shared shortcut translation and blocking listener for monctl frontends.
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
pub use macos::{parse, run, DEFAULT};
#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::{run, DEFAULT};
