use std::process::ExitCode;

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
mod hotkey;

const HELP: &str = "monctl list | monctl [--display N] input [hdmi1|hdmi2|dp|usb-c] [--if-needed]\nmonctl --dry-run input <hdmi1|hdmi2|dp|usb-c>\nmonctl [--display N] hotkey <input> [ctrl+option+b]\nmonctl [--display N] menu [ctrl+option+b]";

fn packet(input: u8) -> [u8; 6] {
    let mut data = [0x84, 3, 0x60, 0, input, 0];
    data[5] = data[..5].iter().fold(0x6e ^ 0x51, |sum, byte| sum ^ byte);
    data
}

const NULL_REPLY: [u8; 3] = [0x6e, 0x80, 0xbe];

fn read_input(
    mut query: impl FnMut(u8) -> Result<[u8; 11], String>,
    wait: impl Fn(u64),
) -> Result<u8, String> {
    let mut reply = query(1)?;
    for delay in [200, 500] {
        if reply[..3] != NULL_REPLY {
            break;
        }
        wait(delay);
        // The U3421WE can return null for isolated requests yet answer
        // two consecutive Get VCP requests with no intervening read.
        reply = query(2)?;
    }
    decode(reply)
}

fn decode(reply: [u8; 11]) -> Result<u8, String> {
    // A DDC null message ends after its checksum. Ignore trailing buffer bytes.
    if reply[..3] == NULL_REPLY {
        return Err("Display returned a DDC null response. Current input is unknown.".into());
    }
    if reply[..5] != [0x6e, 0x88, 2, 0, 0x60] || reply.iter().fold(0x50, |s, b| s ^ b) != 0 {
        return Err(format!("Invalid DDC reply {reply:02x?}"));
    }
    Ok(reply[9])
}

const INPUTS: [(&str, u8, &str); 4] = [
    ("hdmi1", 0x11, "HDMI 1"),
    ("hdmi2", 0x12, "HDMI 2"),
    ("dp", 0x0f, "DP"),
    ("usb-c", 0x1b, "USB-C"),
];

fn input_code(name: &str) -> Result<u8, String> {
    INPUTS.iter().find(|entry| entry.0 == name)
        .map(|entry| entry.1).ok_or_else(|| HELP.to_owned())
}

fn input_name(code: u8) -> &'static str {
    INPUTS.iter().find(|entry| entry.1 == code)
        .map_or("Unknown", |entry| entry.2)
}

fn run() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let mut args: Vec<_> = args.iter().map(String::as_str).collect();
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    if args.is_empty() && std::env::current_exe()
        .is_ok_and(|path| path.ends_with("Contents/MacOS/monctl")) {
        args.push("menu");
    }
    if args.is_empty() || args == ["--help"] || args == ["-h"] {
        println!("{HELP}");
        return Ok(());
    }
    if let ["--dry-run", "input", name] = args.as_slice() {
        let code = input_code(name)?;
        println!("{} ({code:#04x}) packet {:02X?} (dry run)", input_name(code), packet(code));
        return Ok(());
    }
    let mut id = None;
    if args.starts_with(&["--display"]) && args.len() >= 3 {
        id = Some(args[1].parse::<usize>().map_err(|_| HELP)?);
        args.drain(..2);
    }
    let input = match args.as_slice() {
        ["list"] if id.is_none() => return platform::execute(None, true, None),
        #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
        ["menu"] | ["menu", _] => {
            use std::ffi::CString;
            extern "C" {
                fn run_menu(display: usize, key: u32, modifiers: u32, label: *const std::ffi::c_char);
            }
            let combo = args.get(1).copied().unwrap_or("ctrl+option+b");
            let (key, modifiers) = hotkey::parse(combo)?;
            let label = CString::new(combo).map_err(|_| HELP)?;
            if id == Some(0) { return Err(HELP.into()); }
            // The menu copies the label before entering the AppKit event loop.
            unsafe { run_menu(id.unwrap_or(0), key, modifiers, label.as_ptr()); }
            return Ok(());
        }
        #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
        ["hotkey", name] | ["hotkey", name, _] => {
            let combo = args.get(2).copied().unwrap_or("ctrl+option+b");
            return hotkey::listen(id, input_code(name)?, combo);
        }
        ["input"] => None,
        #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
        ["input", name, "--if-needed"] => {
            return platform::execute_checked(id, false, Some(input_code(name)?), true);
        }
        ["input", name] => Some(input_code(name)?),
        _ => return Err(HELP.into()),
    };
    platform::execute(id, false, input)
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => { eprintln!("{message}"); ExitCode::FAILURE }
    }
}

#[cfg(not(all(target_os = "macos", target_arch = "aarch64")))]
mod platform {
    pub fn execute(_: Option<usize>, _: bool, _: Option<u8>) -> Result<(), String> {
        Err("Only Apple Silicon macOS is implemented so far".into())
    }
}

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
mod platform {
    use std::{ffi::{c_char, c_void}, ptr::null, thread::sleep, time::Duration};
    type Handle = *const c_void;
    #[link(name = "IOKit", kind = "framework")]
    extern "C" {
        fn IOServiceMatching(name: *const c_char) -> Handle;
        fn IOServiceGetMatchingServices(port: u32, dict: Handle, iter: *mut u32) -> i32;
        fn IOIteratorNext(iter: u32) -> u32;
        fn IOObjectRelease(object: u32) -> i32;
        fn IORegistryEntryCreateCFProperty(s: u32, key: Handle, alloc: Handle, opts: u32) -> Handle;
        fn IOAVServiceCreateWithService(alloc: Handle, s: u32) -> Handle;
        fn IOAVServiceReadI2C(a: Handle, addr: u32, off: u32, buf: *mut u8, n: u32) -> i32;
        fn IOAVServiceWriteI2C(a: Handle, addr: u32, off: u32, buf: *mut u8, n: u32) -> i32;
    }
    #[link(name = "CoreFoundation", kind = "framework")]
    extern "C" {
        fn CFStringCreateWithCString(a: Handle, value: *const c_char, enc: u32) -> Handle;
        fn CFEqual(a: Handle, b: Handle) -> u8;
        fn CFRelease(a: Handle);
    }
    struct Owned(Handle);
    impl Drop for Owned {
        fn drop(&mut self) { if !self.0.is_null() { unsafe { CFRelease(self.0) } } }
    }
    fn check(rc: i32) -> Result<(), String> {
        if rc == 0 { Ok(()) } else { Err(format!("IOKit error {rc:#x}")) }
    }
    fn discover() -> Result<Vec<(Owned, bool)>, String> {
        let mut devices = Vec::new();
        // Matching consumes the dictionary. Release each registry object after opening it.
        unsafe {
            let key = Owned(CFStringCreateWithCString(null(), c"Location".as_ptr(), 0x08000100));
            let external = Owned(CFStringCreateWithCString(null(), c"External".as_ptr(), 0x08000100));
            let dict = IOServiceMatching(c"DCPAVServiceProxy".as_ptr());
            if dict.is_null() || key.0.is_null() || external.0.is_null() { return Err("IOKit setup failed".into()); }
            let mut iter = 0;
            check(IOServiceGetMatchingServices(0, dict, &mut iter))?;
            loop {
                let s = IOIteratorNext(iter);
                if s == 0 { break; }
                let loc = Owned(IORegistryEntryCreateCFProperty(s, key.0, null(), 0));
                if !loc.0.is_null() && CFEqual(loc.0, external.0) != 0 {
                    let a = Owned(IOAVServiceCreateWithService(null(), s));
                    let mut edid = [0u8; 128];
                    if !a.0.is_null() && IOAVServiceReadI2C(a.0, 0x50, 0, edid.as_mut_ptr(), 128) == 0 {
                        devices.push((a, edid[8..12] == [0x10, 0xac, 0x85, 0xa1]));
                    }
                }
                IOObjectRelease(s);
            }
            IOObjectRelease(iter);
        }
        Ok(devices)
    }
    pub fn execute(id: Option<usize>, list: bool, input: Option<u8>) -> Result<(), String> {
        execute_checked(id, list, input, false)
    }

    pub fn execute_checked(id: Option<usize>, list: bool, input: Option<u8>, check_first: bool) -> Result<(), String> {
        let devices = discover()?;
        if devices.is_empty() { return Err("No readable external display".into()); }
        let mut selected = Vec::new();
        for (index, (device, dell)) in devices.iter().enumerate() {
            let n = index + 1;
            if list { println!("{n}  {}", if *dell { "Dell U3421WE" } else { "External display" }); }
            if id.map_or(*dell, |i| i == n) { selected.push(device); }
        }
        if list { return Ok(()); }
        if selected.len() != 1 { return Err("Run monctl list and select one display with --display N".into()); }
        let a = selected[0].0;
        let wait = |ms| sleep(Duration::from_millis(ms));
        let write = |buf: &mut [u8]| unsafe {
            check(IOAVServiceWriteI2C(a, 0x37, 0x51, buf.as_mut_ptr(), buf.len() as u32))
        };
        wait(50);
        let current = || super::read_input(|requests| {
            for i in 0..requests {
                if i > 0 { wait(65); }
                write(&mut [0x82, 1, 0x60, 0xdc])?;
            }
            wait(50);
            let mut reply = [0; 11];
            unsafe { check(IOAVServiceReadI2C(a, 0x37, 0x51, reply.as_mut_ptr(), 11))?; }
            Ok(reply)
        }, wait);
        if let Some(value) = input {
            if check_first {
                if current()? == value {
                    println!("Already on {}", super::input_name(value));
                    return Ok(());
                }
                wait(50);
            }
            let mut data = super::packet(value);
            let first = write(&mut data);
            wait(65);
            first.or(write(&mut data))?;
            println!("Sent input request {value:#04x}");
        } else {
            let code = current()?;
            let name = super::input_name(code);
            println!("{name} ({code:#04x})");
        }
        Ok(())
    }
}

#[test]
fn input_packets_and_labels() {
    for (arg, code, checksum, label) in [
        ("hdmi1", 0x11, 0xc9, "HDMI 1"),
        ("hdmi2", 0x12, 0xca, "HDMI 2"),
        ("dp", 0x0f, 0xd7, "DP"),
        ("usb-c", 0x1b, 0xc3, "USB-C"),
    ] {
        assert_eq!(input_code(arg), Ok(code));
        assert_eq!(packet(code), [0x84, 3, 0x60, 0, code, checksum]);
        assert_eq!(input_name(code), label);
    }
}

#[test]
fn unknown_input() {
    assert!(input_code("hdmi3").is_err());
    assert_eq!(input_name(0xff), "Unknown");
}

#[test]
fn dell_reply() {
    let mut r = [0x6e, 0x88, 2, 0, 0x60, 0, 0, 0, 27, 27, 0];
    r[10] = r.iter().fold(0x50, |s, b| s ^ b);
    assert_eq!(decode(r), Ok(27));
    r[9] ^= 1;
    assert!(decode(r).is_err());
}

#[test]
fn null_reply_with_trailing_bytes() {
    let reply = [0x6e, 0x80, 0xbe, 0x1e, 0x59, 0x20, 1, 10, 32, 32, 32];
    assert!(decode(reply).unwrap_err().contains("null response"));
}

#[test]
fn retries_only_null_replies() {
    let mut null = [0; 11];
    null[..3].copy_from_slice(&NULL_REPLY);
    let mut usb = [0x6e, 0x88, 2, 0, 0x60, 0, 0, 0, 27, 27, 0];
    usb[10] = usb.iter().fold(0x50, |s, b| s ^ b);
    let mut replies = [null, usb].into_iter();
    let mut attempts = Vec::new();
    let result = read_input(|requests| {
        attempts.push(requests);
        Ok(replies.next().unwrap())
    }, |ms| assert_eq!(ms, 200));
    assert_eq!(result, Ok(27));
    assert_eq!(attempts, [1, 2]);
    assert_eq!(read_input(|n| { assert_eq!(n, 1); Ok(usb) }, |_| panic!()), Ok(27));
    let mut count = 0;
    assert!(read_input(|_| { count += 1; Ok(null) }, |_| {}).is_err());
    assert_eq!(count, 3);
    assert!(read_input(|_| Ok([0; 11]), |_| panic!("unexpected retry")).is_err());
}
