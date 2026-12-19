use monctl_core::{input_code, input_name, packet, SwitchResult, INPUTS};
use std::process::ExitCode;

fn help() -> String {
    let mut text = String::from(
        "Usage:
  monctl list
  monctl [--display N] input
  monctl [--display N] input <source> [--if-needed]
  monctl --dry-run input <source>",
    );
    #[cfg(any(windows, all(target_os = "macos", target_arch = "aarch64")))]
    {
        text.push_str("\n  monctl [--display N] hotkey <source> [shortcut]");
        text.push_str("\n\nDefault shortcut: ");
        text.push_str(monctl_hotkey::DEFAULT);
    }
    let sources = INPUTS.map(|(name, _, _)| name).join(", ");
    text.push_str(&format!("\n\nSources: {sources}"));
    text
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
    let args: Vec<_> = args.iter().map(String::as_str).collect();
    if args.is_empty() || args == ["--help"] || args == ["-h"] {
        println!("{}", help());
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
    let (id, args) = match args.as_slice() {
        ["--display", number, rest @ ..] => {
            let id = number
                .parse::<std::num::NonZeroUsize>()
                .map_err(|_| "Display number must be a positive integer")?;
            (Some(id.get()), rest)
        }
        rest => (None, rest),
    };
    match args {
        ["list"] if id.is_none() => {
            for display in monctl_core::displays()? {
                println!("{}  {}", display.id, display.name);
            }
            Ok(())
        }
        #[cfg(any(windows, all(target_os = "macos", target_arch = "aarch64")))]
        ["hotkey", name] | ["hotkey", name, _] => {
            let code = input_code(name)?;
            let combo = args.get(2).copied().unwrap_or(monctl_hotkey::DEFAULT);
            monctl_hotkey::run(
                combo,
                || {
                    println!(
                        "Listening for {combo} to select {}. Ctrl+C stops listening.",
                        input_name(code)
                    )
                },
                || {
                    if let Err(error) = switch(id, code, false) {
                        eprintln!("{error}")
                    }
                },
            )
        }
        ["input"] => {
            let code = monctl_core::select(id)?.current_input()?;
            println!("{} ({code:#04x})", input_name(code));
            Ok(())
        }
        ["input", name, "--if-needed"] => switch(id, input_code(name)?, true),
        ["input", name] => switch(id, input_code(name)?, false),
        _ => Err(help()),
    }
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

#[test]
fn usage_matches_commands() {
    let usage = help();
    assert!(usage.contains("--dry-run input <source>"));
    for (source, _, _) in INPUTS {
        assert!(usage.contains(source));
    }
    #[cfg(any(windows, all(target_os = "macos", target_arch = "aarch64")))]
    {
        assert!(usage.contains("hotkey <source>"));
        assert!(usage.contains(monctl_hotkey::DEFAULT));
    }
}
