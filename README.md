# monctl

Switch a monitor between an Apple Silicon Mac and a Windows PC from the
menu bar, system tray, or keyboard. Both desktop apps use FastFrame.
The `monctl` command-line tool also works independently.

## Switch between computers

The default shortcuts assume a Dell U3421WE with the Mac connected to
USB-C and the PC connected to HDMI 1. Enable DDC/CI in the monitor settings
and run `monctl-gui` on both computers.

| From | Press | Switch to |
| --- | --- | --- |
| macOS | Control + Option + B | Windows on HDMI 1 |
| Windows | Ctrl + Alt + B | Mac on USB-C |

Release all shortcut keys to switch. Holding a modifier for five seconds
cancels the request so the KVM can stay connected until key-up.

To use the menu, click the monitor icon in the macOS menu bar or right-click
it in the Windows notification area. Choose an input or **Check current input**
to see what the monitor reports.

If you use the monitor’s built-in KVM, pair each video input with the
corresponding USB upstream connection in the monitor settings. The keyboard
and mouse can then follow the video. Use the shortcut on whichever computer
currently has the keyboard.

## Run the desktop app

### macOS · Apple Silicon

Open `monctl-gui.app`. To build it, install Rust
and Xcode Command Line Tools. Run these commands from the repository root.

```sh
./package-macos.sh
open target/release/monctl-gui.app
```

The Mac selects a unique Dell U3421WE by default. To choose a display and
a custom shortcut for one session, quit the app and launch it from Terminal.

```sh
./target/release/monctl-gui --display 1 ctrl+shift+j
```

### Windows · x64

For signed builds, follow the [Windows updater setup](scripts/signing.md).
Keep the verified updater and replace just the ZIP for each release.

For portable use, extract `monctl-windows-x64.zip` and run `monctl-gui.exe`. If the blue
monitor icon is hidden, expand the notification area.

**Automatic** selects the only monitor, even if Windows calls it
**Generic PnP Monitor**. With multiple monitors, it looks for a unique
U3421WE. Choose a numbered display in the tray menu to override automatic
selection until you quit.

With Rust and the MSVC build tools installed, build and launch the app from PowerShell.

```powershell
cargo build --locked --release --workspace
.\target\release\monctl-gui.exe
```

## Command line

The examples assume `monctl` is on your PATH. From the build directory,
use `./monctl` on macOS or `.\monctl.exe` in PowerShell.

| Command | Action |
| --- | --- |
| `monctl list` | List monitors and their display numbers |
| `monctl input` | Read the current input |
| `monctl input hdmi1` | Switch to HDMI 1 |
| `monctl --display 1 input usb-c` | Switch display 1 to USB-C |
| `monctl input dp --if-needed` | Switch to DisplayPort only if a read confirms another input is active |
| `monctl --dry-run input hdmi2` | Preview the DDC/CI packet without contacting the monitor |
| `monctl hotkey usb-c ctrl+shift+j` | Listen for a custom shortcut until you press Ctrl+C |

The CLI accepts `hdmi1`, `hdmi2`, `dp`, and `usb-c`. Available inputs depend
on the monitor. Run `monctl --help` for the commands on your platform.

## Troubleshooting

- **Shortcut unavailable** — Quit any other app or listener using the same
  shortcut. The tray menu still works without the shortcut.
- **Wrong display** — Run `monctl list` and select the display by number.
  Check the number again after reconnecting displays.
- **Input unknown** — Check that DDC/CI is enabled. The Mac app reads the
  input before switching and skips the switch if that read fails. The Windows
  app and plain `monctl input <source>` commands send the request directly.
  A sent request alone does not confirm that the monitor changed inputs.

## Rust workspace

| Package | Responsibility |
| --- | --- |
| [monctl](src/) | Command-line interface |
| [monctl-gui](gui/) | FastFrame menu bar and system tray |
| [monctl-core](core/) | Display selection and monitor control via macOS IOKit or Windows DXVA2 |
| [monctl-hotkey](hotkey/) | Shortcut parsing and platform listeners |

## Acknowledgments

These projects informed monctl’s design and hardware investigation.

- [m1ddc](https://github.com/waydabber/m1ddc) — DDC/CI commands and Dell input controls on Apple Silicon.
- [MonitorInputSwitcher](https://github.com/a-elkaim/MonitorInputSwitcher) and its [macOS port](https://github.com/daniel-keen/MonitorInputSwitcherMacOS) — switching inputs from a tray menu, global shortcut, or CLI.
- [ddcctl_win](https://github.com/pokoblin/ddcctl_win) — monitor control from Rust on Windows.

Both desktop apps use [FastFrame](https://github.com/crmne/fastframe)’s
`fastframe-tray`, which uses [tray-icon](https://github.com/tauri-apps/tray-icon)
on macOS and Windows.

## License

monctl is available under the [MIT License](LICENSE).
See [third-party notices](THIRD-PARTY-NOTICES.txt) for dependency licenses.
