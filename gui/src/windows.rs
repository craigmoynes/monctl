use fastframe_tray::{Config, Event, MenuItem, Tray};
use monctl_core::{displays, input_code, input_name};
use std::sync::mpsc;

enum Signal {
    Tray,
    Shortcut,
    Error(String),
}

fn action(selected: Option<(usize, &str)>, command: &str) -> Result<String, String> {
    // Reopen the physical monitor each time, including after KVM reconnects.
    let display = monctl_core::select(selected.map(|(id, _)| id))?;
    if selected.is_some_and(|(_, name)| display.name != name) {
        return Err("Displays changed. Restart monctl.".into());
    }
    if command == "check" {
        let code = display.current_input()?;
        return Ok(format!(
            "{} · {} ({code:#04x})",
            display.name,
            input_name(code)
        ));
    }
    let code = input_code(command)?;
    display.switch_input(code, false)?;
    Ok(format!("Requested {}", input_name(code)))
}

pub fn run() {
    let (tx, rx) = mpsc::channel();
    let wake = tx.clone();
    let (panels, status) = match displays() {
        Ok(panels) => (panels, String::from("Ready")),
        Err(error) => (Vec::new(), error),
    };
    let mut menu = vec![
        MenuItem::action("status", status).enabled(false),
        MenuItem::action("usb-c", "Switch to Mac (USB-C)"),
        MenuItem::action("hdmi1", "Switch to HDMI 1"),
        MenuItem::action("check", "Check current input"),
        MenuItem::Separator,
        MenuItem::action("auto", "Automatic"),
    ];
    let mut choices = Vec::new();
    // FastFrame requires static menu IDs. Allocate once for the lifetime of this tray.
    for d in panels {
        let key: &'static str = Box::leak(format!("panel-{}", d.id).into_boxed_str());
        menu.push(MenuItem::action(key, format!("{} · {}", d.id, d.name)));
        choices.push((key, d.id, d.name));
    }
    menu.extend([
        MenuItem::Separator,
        MenuItem::action("key", "Ctrl+Alt+B → USB-C").enabled(false),
        MenuItem::action("quit", "Quit monctl"),
    ]);
    let config = Config {
        id: "monctl",
        title: "monctl · Switch to Mac".into(),
        icon: super::icon,
        template_icon: None,
        themed_icon: false,
        menu,
    };
    let Some(mut tray) = Tray::spawn(config, move || {
        let _ = wake.send(Signal::Tray);
    }) else {
        return;
    };
    std::thread::spawn(move || {
        if let Err(e) = monctl_hotkey::run(
            monctl_hotkey::DEFAULT,
            || {},
            || {
                let _ = tx.send(Signal::Shortcut);
            },
        ) {
            let _ = tx.send(Signal::Error(e));
        }
    });
    let mut selected = None;

    tray.set_label("auto", "✓ Automatic");
    // FastFrame owns the Win32 tray thread. Serialize hardware calls here.
    while let Ok(signal) = rx.recv() {
        let events = match signal {
            Signal::Tray => tray.events(),
            Signal::Shortcut => vec![Event::Menu("usb-c")],
            Signal::Error(e) => {
                tray.set_label("key", e);
                continue;
            }
        };
        for event in events {
            let Event::Menu(cmd) = event else { continue };
            match cmd {
                "quit" => return,
                "usb-c" | "hdmi1" | "check" => {
                    tray.set_label("status", "Contacting monitor…");
                    let text = action(selected, cmd).unwrap_or_else(|e| e);
                    tray.set_label("status", &text);
                    tray.set_tooltip(text);
                    continue;
                }
                "auto" => {
                    selected = None;
                }
                _ => {
                    let Some((_, id, label)) = choices.iter().find(|c| c.0 == cmd) else {
                        continue;
                    };
                    selected = Some((*id, label.as_str()));
                }
            }
            tray.set_label("status", "Ready");
            tray.set_label(
                "auto",
                if selected.is_none() {
                    "✓ Automatic"
                } else {
                    "Automatic"
                },
            );
            for (key, id, label) in &choices {
                let mark = if selected.is_some_and(|(n, _)| n == *id) {
                    "✓ "
                } else {
                    ""
                };
                tray.set_label(key, format!("{mark}{id} · {label}"));
            }
        }
    }
}
