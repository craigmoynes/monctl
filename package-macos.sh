#!/bin/sh
set -eu
cd "$(dirname "$0")"
case "${1:-}" in
    "") name=monctl; manifest=Cargo.toml ;;
    --fastframe) name=monctl-gui; manifest=gui/Cargo.toml ;;
    *) echo "Usage: $0 [--fastframe]" >&2; exit 2 ;;
esac
cargo build --release -p "$name"
dir="${CARGO_TARGET_DIR:-target}/release"
app="$dir/$name.app"
mkdir -p "$app/Contents/MacOS"
install -m 755 "$dir/$name" "$app/Contents/MacOS/$name"
cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>CFBundleExecutable</key><string>$name</string>
<key>CFBundleIdentifier</key><string>com.craigmoynes.$name</string>
<key>CFBundleName</key><string>$name</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>$(awk -F'"' '/^version =/ {print $2; exit}' "$manifest")</string>
<key>LSUIElement</key><true/>
</dict></plist>
PLIST
plutil -lint "$app/Contents/Info.plist"
codesign --force --sign - "$app"
codesign --verify --strict "$app"
