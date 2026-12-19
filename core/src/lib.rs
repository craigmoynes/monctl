//! Synchronous display control. Run hardware calls off the UI thread.
#[cfg(any(test, all(target_os = "macos", target_arch = "aarch64")))]
mod ddc;
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
mod macos;
#[cfg(windows)]
mod windows;

pub fn packet(input: u8) -> [u8; 6] {
    let mut data = [0x84, 3, 0x60, 0, input, 0];
    data[5] = data[..5].iter().fold(0x6e ^ 0x51, |sum, byte| sum ^ byte);
    data
}

pub const INPUTS: [(&str, u8, &str); 4] = [
    ("hdmi1", 0x11, "HDMI 1"),
    ("hdmi2", 0x12, "HDMI 2"),
    ("dp", 0x0f, "DP"),
    ("usb-c", 0x1b, "USB-C"),
];

pub fn input_code(name: &str) -> Result<u8, String> {
    INPUTS
        .iter()
        .find(|entry| entry.0 == name)
        .map(|entry| entry.1)
        .ok_or_else(|| format!("Unknown input {name}"))
}

pub fn input_name(code: u8) -> &'static str {
    INPUTS
        .iter()
        .find(|entry| entry.1 == code)
        .map_or("Unknown", |entry| entry.2)
}

#[derive(Debug, PartialEq, Eq)]
pub enum SwitchResult {
    AlreadyActive,
    Sent,
}

pub struct Display {
    pub id: usize,
    pub name: String,
    default: bool,
    device: Box<dyn Backend>,
}

pub fn displays() -> Result<Vec<Display>, String> {
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    {
        let devices = macos::discover()?;
        if devices.is_empty() {
            return Err("No readable external display".into());
        }
        Ok(devices
            .into_iter()
            .enumerate()
            .map(|(i, (device, dell))| Display {
                id: i + 1,
                name: if dell {
                    "Dell U3421WE"
                } else {
                    "External display"
                }
                .into(),
                default: dell,
                device: Box::new(device),
            })
            .collect())
    }
    #[cfg(windows)]
    return windows::discover();
    #[cfg(not(any(windows, all(target_os = "macos", target_arch = "aarch64"))))]
    Err("Requires Windows or Apple Silicon macOS".into())
}

/// Windows often reports the Dell as Generic PnP Monitor. Accept a sole
/// panel there, otherwise require a unique Dell match or an explicit ID.
pub fn select(id: Option<usize>) -> Result<Display, String> {
    choose_display(displays()?, id, cfg!(windows))
}

fn choose_display(
    devices: Vec<Display>,
    id: Option<usize>,
    allow_sole: bool,
) -> Result<Display, String> {
    let sole = allow_sole && devices.len() == 1;
    let mut matches = devices
        .into_iter()
        .filter(|d| id.map_or(sole || d.default, |n| n == d.id));
    match (matches.next(), matches.next()) {
        (Some(d), None) => Ok(d),
        _ => Err("Select one display by number".into()),
    }
}

trait Backend {
    fn current_input(&self) -> Result<u8, String>;
    fn send(&self, value: u8) -> Result<(), String>;
}

impl Display {
    pub fn current_input(&self) -> Result<u8, String> {
        self.device.current_input()
    }
    pub fn switch_input(&self, value: u8, check_first: bool) -> Result<SwitchResult, String> {
        if check_first && self.current_input()? == value {
            return Ok(SwitchResult::AlreadyActive);
        }
        self.device.send(value)?;
        Ok(SwitchResult::Sent)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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
}

#[cfg(test)]
mod direct_switch {
    use super::*;
    struct WriteOnly;
    impl Backend for WriteOnly {
        fn current_input(&self) -> Result<u8, String> {
            Err("read failed".into())
        }
        fn send(&self, value: u8) -> Result<(), String> {
            assert_eq!(value, 0x1b);
            Ok(())
        }
    }

    #[test]
    fn direct_usb_c_does_not_require_readback() {
        let display = Display {
            id: 1,
            name: "Dell".into(),
            default: true,
            device: Box::new(WriteOnly),
        };
        let usb = input_code("usb-c").unwrap();
        assert_eq!(display.switch_input(usb, false), Ok(SwitchResult::Sent));
        assert!(display.switch_input(usb, true).is_err());
    }
}

#[cfg(test)]
mod selection {
    use super::*;
    fn panel(id: usize, default: bool) -> Display {
        struct Unused;
        impl Backend for Unused {
            fn current_input(&self) -> Result<u8, String> {
                panic!("selection must not query")
            }
            fn send(&self, _: u8) -> Result<(), String> {
                panic!("selection must not switch")
            }
        }
        Display {
            id,
            default,
            name: if default {
                "Dell U3421WE"
            } else {
                "Generic PnP Monitor"
            }
            .into(),
            device: Box::new(Unused),
        }
    }
    #[test]
    fn sole_windows_panel_respects_explicit_id() {
        assert_eq!(
            choose_display(vec![panel(1, false)], None, true)
                .unwrap()
                .id,
            1
        );
        assert!(choose_display(vec![panel(1, false)], Some(2), true).is_err());
        assert!(choose_display(vec![panel(1, false)], None, false).is_err());
    }
    #[test]
    fn multiple_panels_require_unique_match() {
        let panels = |a, b| vec![panel(1, a), panel(2, b)];
        assert!(choose_display(panels(false, false), None, true).is_err());
        assert!(choose_display(panels(true, true), None, true).is_err());
        assert_eq!(
            choose_display(panels(false, true), None, true).unwrap().id,
            2
        );
        assert_eq!(
            choose_display(panels(false, true), Some(1), true)
                .unwrap()
                .id,
            1
        );
    }
}
