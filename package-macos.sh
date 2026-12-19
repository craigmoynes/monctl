#!/bin/sh
set -eu
cd "$(dirname "$0")"
if [ "$#" -ne 0 ]; then
    echo "Usage: $0" >&2
    exit 2
fi
name=monctl-gui
cargo build --locked --release -p "$name"
dir="${CARGO_TARGET_DIR:-target}/release"
app="$dir/$name.app"
mkdir -p "$app/Contents/MacOS"
install -m 755 "$dir/$name" "$app/Contents/MacOS/$name"
mkdir -p "$app/Contents/Resources"
cp LICENSE THIRD-PARTY-NOTICES.txt "$app/Contents/Resources/"
cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>CFBundleExecutable</key><string>$name</string>
<key>CFBundleIdentifier</key><string>com.craigmoynes.$name</string>
<key>CFBundleName</key><string>$name</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>$(awk -F'"' '/^version =/ {print $2; exit}' gui/Cargo.toml)</string>
<key>LSUIElement</key><true/>
</dict></plist>
PLIST
plutil -lint "$app/Contents/Info.plist"
codesign --force --sign - "$app"
codesign --verify --strict "$app"
