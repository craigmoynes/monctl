use std::process::ExitCode;

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
mod hotkey;

const HELP: &str = "monctl list | monctl [--display N] input [hdmi1|hdmi2|dp|usb-c] [--if-needed]\nmonctl --dry-run input <hdmi1|hdmi2|dp|usb-c>\nmonctl [--display N] hotkey <input> [ctrl+option+b]\nmonctl [--display N] menu [ctrl+option+b]";

use monctl_core::{input_name, packet, SwitchResult};

fn input_code(name: &str) -> Result<u8, String> {
    monctl_core::input_code(name).map_err(|_| HELP.to_owned())
}

fn switch(id: Option<usize>, code: u8, check_first: bool) -> Result<(), String> {
    match monctl_core::select(id)?.switch_input(code, check_first)? {
        SwitchResult::AlreadyActive => println!("Already on {}", input_name(code)),
        SwitchResult::Sent => println!("Sent input request {code:#04x}"),
    }
    Ok(())
}

fn run() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let mut args: Vec<_> = args.iter().map(String::as_str).collect();
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    if args.is_empty()
        && std::env::current_exe().is_ok_and(|path| path.ends_with("Contents/MacOS/monctl"))
    {
        args.push("menu");
    }
    if args.is_empty() || args == ["--help"] || args == ["-h"] {
        println!("{HELP}");
        return Ok(());
    }
    if let ["--dry-run", "input", name] = args.as_slice() {
        let code = input_code(name)?;
        println!(
            "{} ({code:#04x}) packet {:02X?} (dry run)",
            input_name(code),
            packet(code)
        );
        return Ok(());
    }
    let mut id = None;
    if args.starts_with(&["--display"]) && args.len() >= 3 {
        id = Some(args[1].parse::<usize>().map_err(|_| HELP)?);
        args.drain(..2);
    }
    let input = match args.as_slice() {
        ["list"] if id.is_none() => {
            for display in monctl_core::displays()? {
                println!("{}  {}", display.id, display.name);
            }
            return Ok(());
        }
        #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
        ["menu"] | ["menu", _] => {
            use std::ffi::CString;
            extern "C" {
                fn run_menu(
                    display: usize,
                    key: u32,
                    modifiers: u32,
                    label: *const std::ffi::c_char,
                );
            }
            let combo = args.get(1).copied().unwrap_or("ctrl+option+b");
            let (key, modifiers) = hotkey::parse(combo)?;
            let label = CString::new(combo).map_err(|_| HELP)?;
            if id == Some(0) {
                return Err(HELP.into());
            }
            // The menu copies the label before entering the AppKit event loop.
            unsafe {
                run_menu(id.unwrap_or(0), key, modifiers, label.as_ptr());
            }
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
            return switch(id, input_code(name)?, true);
        }
        ["input", name] => Some(input_code(name)?),
        _ => return Err(HELP.into()),
    };
    if let Some(code) = input {
        return switch(id, code, false);
    }
    let code = monctl_core::select(id)?.current_input()?;
    println!("{} ({code:#04x})", input_name(code));
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}
