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

#[path = "shortcut.rs"]
mod shortcut;
pub(crate) use shortcut::parse;

pub fn listen(display: Option<usize>, input: u8, combo: &str) -> Result<(), String> {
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
    println!(
        "Listening for {combo} to select {}. Ctrl+C stops listening.",
        super::input_name(input)
    );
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
        if let Err(error) = super::switch(display, input, false) {
            eprintln!("{error}");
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
