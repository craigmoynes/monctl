use std::ffi::c_void;

#[repr(C)]
struct EventType {
    class: u32,
    kind: u32,
}
#[repr(C)]
struct HotKeyId {
    signature: u32,
    id: u32,
}
type Handle = *mut c_void;

#[link(name = "Carbon", kind = "framework")]
extern "C" {
    fn GetApplicationEventTarget() -> Handle;
    fn RegisterEventHotKey(
        key: u32,
        modifiers: u32,
        id: HotKeyId,
        target: Handle,
        options: u32,
        registration: *mut Handle,
    ) -> i32;
    fn ReceiveNextEvent(
        count: u32,
        types: *const EventType,
        timeout: f64,
        remove: u8,
        event: *mut Handle,
    ) -> i32;
    fn ReleaseEvent(event: Handle);
    fn UnregisterEventHotKey(registration: Handle) -> i32;
}

pub const DEFAULT: &str = "ctrl+option+b";
pub fn parse(combo: &str) -> Result<(u32, u32), String> {
    let lower = combo.to_ascii_lowercase();
    let mut parts = lower.split('+');
    let key = parts.next_back().unwrap_or("");
    // ANSI physical key positions from Carbon Events.h, indexed by letter.
    let codes = [
        0, 11, 8, 2, 14, 3, 5, 4, 34, 38, 40, 37, 46, 45, 31, 35, 12, 15, 1, 17, 32, 9, 13, 7, 16,
        6,
    ];
    if key.len() != 1 || !key.as_bytes()[0].is_ascii_lowercase() {
        return Err("End the shortcut with a letter, e.g. ctrl+option+b".into());
    }
    let mut modifiers = 0;
    for part in parts {
        let bit = match part {
            "cmd" => 1 << 8,
            "shift" => 1 << 9,
            "option" => 1 << 11,
            "ctrl" => 1 << 12,
            _ => return Err(format!("Unknown modifier '{part}'")),
        };
        if modifiers & bit != 0 {
            return Err(format!("Repeated modifier '{part}'"));
        }
        modifiers |= bit;
    }
    if modifiers & !(1 << 9) == 0 {
        return Err("Include ctrl, option or cmd".into());
    }
    Ok((codes[(key.as_bytes()[0] - b'a') as usize], modifiers))
}

pub fn run(combo: &str, ready: impl FnOnce(), mut pressed: impl FnMut()) -> Result<(), String> {
    let (key, modifiers) = parse(combo)?;
    let id = HotKeyId {
        signature: u32::from_be_bytes(*b"mnct"),
        id: 1,
    };
    let mut registration = std::ptr::null_mut();
    // This process registers just one shortcut. Wait for release so holding
    // the keys cannot repeatedly trigger input changes.
    let released = EventType {
        class: u32::from_be_bytes(*b"keyb"),
        kind: 6,
    };
    let status = unsafe {
        RegisterEventHotKey(
            key,
            modifiers,
            id,
            GetApplicationEventTarget(),
            0,
            &mut registration,
        )
    };
    if status != 0 {
        return Err(format!(
            "Cannot register {combo} (Carbon {status}). Check for another app using it."
        ));
    }
    ready();
    loop {
        let mut event = std::ptr::null_mut();
        let status = unsafe { ReceiveNextEvent(1, &released, -1.0, 1, &mut event) };
        if status != 0 {
            unsafe {
                UnregisterEventHotKey(registration);
            }
            return Err(format!("Cannot receive shortcut (Carbon {status})"));
        }
        unsafe {
            ReleaseEvent(event);
        }
        if wait_for_modifiers() {
            pressed();
        }
    }
}

#[test]
fn shortcuts() {
    assert_eq!(parse("ctrl+option+B"), Ok((11, 0x1800)));
    assert_eq!(parse("cmd+shift+a"), Ok((0, 0x300)));
    for bad in ["b", "shift+b", "ctrl+ctrl+b", "ctrl+", "ctrl+bb", "bad+b"] {
        assert!(parse(bad).is_err());
    }
}

#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGEventSourceFlagsState(state: i32) -> u64;
}

/// Carbon reports the letter release separately from the modifiers.
pub fn wait_for_modifiers() -> bool {
    const HID_SYSTEM_STATE: i32 = 1;
    const SHIFT_CTRL_OPTION_COMMAND: u64 = 0xf << 17;
    super::wait_for_release(|| unsafe {
        CGEventSourceFlagsState(HID_SYSTEM_STATE) & SHIFT_CTRL_OPTION_COMMAND != 0
    })
}
