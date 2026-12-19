#!/bin/sh
set -eu
cd "$(dirname "$0")"
cargo build --release
dir="${CARGO_TARGET_DIR:-target}/release"
app="$dir/monctl.app"
mkdir -p "$app/Contents/MacOS"
install -m 755 "$dir/monctl" "$app/Contents/MacOS/monctl"
cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>CFBundleExecutable</key><string>monctl</string>
<key>CFBundleIdentifier</key><string>com.craigmoynes.monctl</string>
<key>CFBundleName</key><string>monctl</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>$(awk -F'"' '/^version =/ {print $2; exit}' Cargo.toml)</string>
<key>LSUIElement</key><true/>
</dict></plist>
PLIST
plutil -lint "$app/Contents/Info.plist"
codesign --force --sign - "$app"
codesign --verify --strict "$app"
