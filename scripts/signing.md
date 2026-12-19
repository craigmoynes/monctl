# Signed Windows releases from macOS

## Prepare the Mac once

Install the Rust target, OpenSSL and osslsigncode. Put the LLVM-MinGW
toolchain on PATH or unpack it under `target/llvm-mingw-*/bin`.

```sh
rustup target add x86_64-pc-windows-gnullvm
brew install openssl osslsigncode
./package-windows.sh --init
```

Only initialize a new identity once. The script refuses to replace an
existing one. It creates a three-year RSA code-signing certificate and an
unencrypted private key under `~/.config/monctl/windows-signing/`. The
directory is owner-only (0700) and the key is mode 0600. Keep this directory
private, use an encrypted backup, and never send the key to Windows.
Anyone with the key can authorize executable updates.

## Build an update

```sh
./package-windows.sh
```

The script signs copies of the two Windows executables, verifies each
Authenticode signature, and signs a manifest covering the exact bytes of
both executables and WINDOWS.txt. The signed ZIP replaces
`target/monctl-windows-x64.zip` after verification. Raw Cargo outputs stay
unsigned. The script also exports the public certificate as
`target/monctl.cer`. No certificate import is required.

To test the archive on a machine with PowerShell 7, run
`pwsh -NoProfile -File scripts/test-windows-release.ps1`.

## Set up the Windows PC once

Copy **target/update-monctl.ps1** directly from the signing Mac to a
dedicated folder on the PC. The file in scripts/ is a template. Keep the
generated updater separate from downloaded updates. Its embedded
certificate fingerprint is the trust anchor.

In PowerShell, open that folder and run
`Get-FileHash .\update-monctl.ps1 -Algorithm SHA256`. Compare the entire
hash with the updater hash printed by the Mac. If it differs, stop.
If Windows marked the verified script as downloaded, run
`Unblock-File -LiteralPath .\update-monctl.ps1` once after checking it.
Follow local script execution policy. No admin rights or system trust
changes are needed. Quit any portable copy of monctl before the first run.

## Install or update

Put the ZIP beside the trusted updater without extracting it. Run from
that folder in PowerShell.

```powershell
.\update-monctl.ps1 -VerifyOnly
.\update-monctl.ps1
```

Verification runs on every install. You can also pass `-Zip` with a path.
The updater checks the pinned signer, validity period, signature and file
hashes before changing the installation. It unblocks only the two verified
executables. It stops only the tray app in `%LOCALAPPDATA%\monctl`,
replaces both binaries there and starts the tray. It attempts to restore
the old files if replacement fails or the GUI exits within 1.5 seconds.

For subsequent releases, transfer just the ZIP. The updater accepts
older valid releases from the same signer, so keep track of which build
you transfer. When the certificate expires or you rotate the key, repeat
the trusted updater setup with the new fingerprint. There is no public
timestamp or public publisher trust. Self-signing does not guarantee
that SmartScreen will suppress a warning.
