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
message with no input value. During Rust testing, discovery worked but
neither offset `0x51` nor `0x00` produced an input value at 50 or 120 ms.
