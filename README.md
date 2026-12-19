# monctl

A Rust CLI for reading and switching external monitor inputs on Apple Silicon Macs.

## Build and inspect

```sh
cargo build --release
./target/release/monctl list
./target/release/monctl input
```

Run these commands in a local Terminal with access to display hardware.
By default, input commands select a single Dell U3421WE. To select a display
by its number from the current list, use `monctl --display 1 input`.

## Switch inputs

`./target/release/monctl input hdmi1` requests HDMI 1. Other accepted names
are `hdmi2`, `dp` and `usb-c`. Switching can move the display and attached
KVM devices away from the Mac. Success means at least one write succeeded.
The CLI does not verify the resulting input.

## Dell U3421WE hardware notes

The Objective-C DellSwitch3 prototype successfully switched to HDMI 1
with two identical writes 65 ms apart, after an initial 50 ms wait.
The earlier single-write versions were unreliable. Preserve the second
write even when the first succeeds. Both use address `0x37`, subaddress
`0x51` and payload `84 03 60 00 11 C9` (VCP feature `0x60`).

The prototype reported USB-C as `0x1B1B`. The CLI uses the low byte of
the validated reply. It sends `82 01 60 DC`, waits 50 ms and reads 11 bytes
at offset `0x51`. A reply starting with `6E 80 BE` is a complete null
message with no input value.

The Rust CLI subsequently read USB-C (0x1B) successfully. The cause of the
earlier null reply remains unknown. Both default and custom shortcuts
worked for switching from USB-C to HDMI 1.

## Verify inputs

Preview a packet without accessing the monitor with
`./target/release/monctl --dry-run input hdmi1`. Replace `hdmi1` with
`hdmi2`, `dp` or `usb-c` to check the other packets.

Rust hardware switching still needs confirmation for HDMI 2, DisplayPort
and USB-C. Before testing a connected source, make sure you can return
using the monitor controls. Run the command without `--dry-run` and check
video, keyboard and mouse on the destination. Reading USB-C while already
connected does not establish that switching back to USB-C works.

## Global shortcut on Apple Silicon

For a Mac on USB-C and a second computer on HDMI 1, quit KVM 3 if it
still owns Control–Option–B. Start the listener in Terminal with

```sh
./target/release/monctl hotkey hdmi1
```

Release Control–Option–B to switch to HDMI 1. Keep Terminal open.
Ctrl+C stops the listener. To choose a different shortcut, run
`./target/release/monctl hotkey hdmi1 ctrl+shift+j` instead. Use one
physical A–Z key (US layout) with ctrl, option or cmd, plus optional shift.

Once the keyboard moves to the other computer, the Mac cannot receive
that keyboard's shortcut. Return to USB-C using the monitor controls
or a switch command on the other computer.

## Menu bar app

On Apple Silicon with Rust and Xcode Command Line Tools installed, run
`./package-macos.sh` and open `target/release/monctl.app` in Finder.
The bundle is signed locally for testing. Quit any existing hotkey listener
first so the app can register Control–Option–B.

Click **monctl** in the menu bar to check the current input, switch to
HDMI 1 or USB-C, or quit. Reopen the menu to see the last command result.
The app does not poll the monitor. The shortcut requests HDMI 1. If the
shortcut is unavailable, the menu still works.

For a custom shortcut, quit the app and run
`./target/release/monctl menu ctrl+shift+j`. To select a particular
display use `./target/release/monctl --display 1 menu`.

The native AppKit menu in `src/menu.m` is linked into the Rust executable.
It runs that same executable with CLI arguments for each display operation.

The menu and its shortcut use `input <source> --if-needed`. They query
the monitor first and skip the write if the source is already active or
the read fails. For a DDC null reply, the reader tries again after 200 ms
and then 500 ms. Each retry sends two Get VCP requests 65 ms apart
before reading once, 50 ms after the second request. This recovered
USB-C reads on the U3421WE when isolated queries repeatedly returned
null. These requests do not change inputs.

If the input remains unknown, check again once the
display settles. Plain CLI writes and the standalone hotkey command
still send the request directly.

## Rust workspace

- `monctl-core` in `core/` owns display selection, DDC/CI packets, retries
  and input switching. The Apple Silicon IOKit backend lives in
  `core/src/macos.rs`. Run `cargo test -p monctl-core` to test it without
  building the menu.
- `monctl` owns CLI parsing, output, shortcuts and the current AppKit menu.
  Future GUI clients can depend on `monctl-core` directly. Discover and
  use displays on a worker thread because monitor calls are synchronous.

Run `cargo test --workspace` to test both packages.

## FastFrame tray preview (Apple Silicon)

Build the separate Rust menu with `./package-macos.sh --fastframe`.
Quit the original menu or CLI listener to free Control–Option–B, then run
`open target/release/monctl-gui.app`. Look for the monitor icon in the
menu bar. The original `monctl.app` remains available.

The GUI uses fastframe-tray v0.20.0 from GitHub and calls monctl-core
directly on a worker thread. Cargo needs network access for the initial
dependency fetch. Build just the GUI with `cargo build -p monctl-gui`.

The checkmark represents the last confirmed input. Startup and **Check
current input** read the display. After a switch request, check again
to confirm the new source. There is no background polling. The HDMI 1
shortcut and both menu actions use the checked switching path.

For a custom display and shortcut, quit the GUI and run
`cargo run -p monctl-gui -- --display 1 ctrl+shift+j`. Options apply to
that launch only. Quit from the menu to release the shortcut.
