use dispatch2::DispatchQueue;
use fastframe_tray::{Config, Event, MenuItem, Tray};
use monctl_core::{input_code, input_name, select, SwitchResult};
use objc2::MainThreadMarker;
use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy};
use std::{cell::RefCell, ffi::c_void, ptr::null_mut};

const SOURCES: [&str; 2] = ["hdmi1", "usb-c"];
struct State {
    tray: Tray,
    busy: bool,
    display: Option<usize>,
}
thread_local! { static STATE:RefCell<Option<State>>=const {RefCell::new(None)}; }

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
                pixels[(y * size + x) * 4 + 3] = 255;
            }
        }
    }
    pixels
}

fn label(source: &str, active: Option<u8>) -> String {
    let code = input_code(source).unwrap();
    let mark = if active == Some(code) { "✓ " } else { "" };
    format!("{mark}{}", input_name(code))
}

fn update(busy: bool, text: &str, active: Option<u8>) {
    if !busy {
        eprintln!("{text}");
    }
    STATE.with_borrow_mut(|slot| {
        let state = slot.as_mut().unwrap();
        state.busy = busy;
        state.tray.set_label("status", text);
        state.tray.set_enabled("check", !busy);
        for id in SOURCES {
            state.tray.set_label(id, label(id, active));
            state.tray.set_enabled(id, !busy);
        }
    });
}

fn request(action: &'static str) {
    let Some(display) = STATE.with_borrow(|s| s.as_ref().filter(|s| !s.busy).map(|s| s.display))
    else {
        return;
    };
    update(true, "Checking input…", None);
    std::thread::spawn(move || {
        let result = execute(display, action);
        DispatchQueue::main().exec_async(move || match result {
            Ok((message, active)) => update(false, &message, active),
            Err(error) => update(false, &error, None),
        });
    });
}

fn execute(display: Option<usize>, action: &str) -> Result<(String, Option<u8>), String> {
    let monitor = select(display)?;
    if action == "check" {
        let current = monitor.current_input()?;
        return Ok((
            format!(
                "{} · {} ({current:#04x})",
                monitor.name,
                input_name(current)
            ),
            Some(current),
        ));
    }
    let code = input_code(action)?;
    let name = input_name(code);
    Ok(match monitor.switch_input(code, true)? {
        SwitchResult::AlreadyActive => (format!("Already on {name}"), Some(code)),
        SwitchResult::Sent => (format!("Requested {name}"), None),
    })
}

fn events() {
    let events = STATE.with_borrow(|s| s.as_ref().unwrap().tray.events());
    for event in events {
        match event {
            Event::Menu("quit") => {
                NSApplication::sharedApplication(MainThreadMarker::new().unwrap()).terminate(None)
            }
            Event::Menu(id @ ("check" | "hdmi1" | "usb-c")) => request(id),
            _ => {}
        }
    }
}

type Handle = *mut c_void;
#[repr(C)]
struct Pair(u32, u32);
#[link(name = "Carbon", kind = "framework")]
extern "C" {
    fn GetApplicationEventTarget() -> Handle;
    fn InstallEventHandler(
        target: Handle,
        callback: extern "C" fn(Handle, Handle, Handle) -> i32,
        count: u32,
        types: *const Pair,
        data: Handle,
        out: *mut Handle,
    ) -> i32;
    fn RegisterEventHotKey(
        key: u32,
        modifiers: u32,
        id: Pair,
        target: Handle,
        options: u32,
        out: *mut Handle,
    ) -> i32;
}
extern "C" fn shortcut(_: Handle, _: Handle, _: Handle) -> i32 {
    DispatchQueue::main().exec_async(|| request("hdmi1"));
    0
}

fn register(key: u32, mods: u32) -> bool {
    let mut registration = null_mut();
    // Carbon copies the event spec and retains the registration until process exit.
    // Only one hotkey is registered, on key release, as in the CLI listener.
    unsafe {
        let target = GetApplicationEventTarget();
        InstallEventHandler(
            target,
            shortcut,
            1,
            &Pair(u32::from_be_bytes(*b"keyb"), 6),
            null_mut(),
            null_mut(),
        ) == 0
            && RegisterEventHotKey(
                key,
                mods,
                Pair(u32::from_be_bytes(*b"mnct"), 1),
                target,
                0,
                &mut registration,
            ) == 0
    }
}

pub fn run() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let mut args = args.as_slice();
    let mut display = None;
    if let [flag, n, rest @ ..] = args {
        if flag == "--display" {
            display = Some(
                n.parse::<usize>()
                    .ok()
                    .filter(|n| *n > 0)
                    .ok_or("Invalid display number")?,
            );
            args = rest;
        }
    }
    let combo = match args {
        [] => "ctrl+option+b",
        [s] => s.as_str(),
        _ => return Err("Usage: monctl-gui [--display N] [ctrl+option+b]".into()),
    };
    let (key, mods) = super::shortcut::parse(combo)?;
    let app = NSApplication::sharedApplication(MainThreadMarker::new().unwrap());
    app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
    let hint = if register(key, mods) {
        format!("HDMI 1 — {combo}")
    } else {
        format!("Shortcut unavailable — {combo}")
    };
    let config = Config {
        id: "monctl",
        title: "monctl".into(),
        icon,
        template_icon: Some(icon),
        themed_icon: false,
        menu: vec![
            MenuItem::action("status", "Checking input…").enabled(false),
            MenuItem::action("check", "Check current input"),
            MenuItem::Separator,
            MenuItem::action("hdmi1", "HDMI 1"),
            MenuItem::action("usb-c", "USB-C"),
            MenuItem::Separator,
            MenuItem::action("shortcut", hint).enabled(false),
            MenuItem::action("quit", "Quit monctl"),
        ],
    };
    let mut tray = Tray::spawn(config, || DispatchQueue::main().exec_async(events))
        .ok_or("Tray unavailable")?;
    tray.create_item();
    STATE.with_borrow_mut(|s| {
        *s = Some(State {
            tray,
            busy: false,
            display,
        })
    });
    request("check");
    app.run();
    Ok(())
}

#[test]
fn only_mark_confirmed_source() {
    assert_eq!(label("usb-c", Some(27)), "✓ USB-C");
    assert_eq!(label("hdmi1", Some(27)), "HDMI 1");
    assert_eq!(label("hdmi1", None), "HDMI 1");
}
