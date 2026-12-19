use std::{io, ptr::null_mut};
use windows_sys::Win32::UI::{
    Input::KeyboardAndMouse::{
        GetAsyncKeyState, RegisterHotKey, UnregisterHotKey, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT,
        MOD_SHIFT, VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT,
    },
    WindowsAndMessaging::{GetMessageW, MSG, WM_HOTKEY},
};

pub const DEFAULT: &str = "ctrl+alt+b";

fn parse(combo: &str) -> Result<(u32, u32), String> {
    let lower = combo.to_ascii_lowercase();
    let mut parts = lower.split('+');
    let key = parts.next_back().unwrap_or("");
    if key.len() != 1 || !key.as_bytes()[0].is_ascii_lowercase() {
        return Err("Use a letter such as ctrl+alt+b".into());
    }
    let mut mods = 0;
    for part in parts {
        let flag = match part {
            "ctrl" => MOD_CONTROL,
            "shift" => MOD_SHIFT,
            "alt" => MOD_ALT,
            _ => return Err(format!("Invalid modifier {part}")),
        };
        if mods & flag != 0 {
            return Err(format!("Duplicate modifier {part}"));
        }
        mods |= flag;
    }
    if mods & (MOD_CONTROL | MOD_ALT) == 0 {
        return Err("Include ctrl or alt".into());
    }
    Ok((
        mods | MOD_NOREPEAT,
        key.as_bytes()[0].to_ascii_uppercase().into(),
    ))
}

pub fn run(combo: &str, ready: impl FnOnce(), mut pressed: impl FnMut()) -> Result<(), String> {
    let (mods, key) = parse(combo)?;
    // Thread-owned hotkey. Windows releases it when this thread exits.
    if unsafe { RegisterHotKey(null_mut(), 1, mods, key) } == 0 {
        return Err(format!(
            "{combo} unavailable: {}",
            io::Error::last_os_error()
        ));
    }
    struct Registration;
    impl Drop for Registration {
        fn drop(&mut self) {
            // Always unregister on the registering thread, including on message errors.
            unsafe {
                UnregisterHotKey(null_mut(), 1);
            }
        }
    }
    let _registration = Registration;
    ready();
    let mut msg = MSG::default();
    loop {
        match unsafe { GetMessageW(&mut msg, null_mut(), 0, 0) } {
            -1 => return Err(io::Error::last_os_error().to_string()),
            0 => break,
            _ if msg.message == WM_HOTKEY && msg.wParam == 1 => {
                // WM_HOTKEY fires on key-down. Generic modifier codes cover both sides.
                let keys = [key as u16, VK_CONTROL, VK_MENU, VK_SHIFT, VK_LWIN, VK_RWIN];
                if super::wait_for_release(|| {
                    keys.iter()
                        .any(|&vk| unsafe { GetAsyncKeyState(i32::from(vk)) < 0 })
                }) {
                    pressed();
                }
            }
            _ => {}
        }
    }
    Ok(())
}

#[test]
fn shortcut() {
    assert_eq!(
        parse("Ctrl+Alt+B"),
        Ok((MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, 66))
    );
    for invalid in ["b", "shift+b", "alt+alt+b", "ctrl+", "ctrl+bb"] {
        assert!(parse(invalid).is_err())
    }
}
