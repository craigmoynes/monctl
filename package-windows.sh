#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
identity="${HOME}/.config/monctl/windows-signing"
key="$identity/key.pem"
cert="$identity/cert.pem"
if [[ ${1:-} == --init && $# == 1 ]]; then
    umask 077
    mkdir -p "$(dirname "$identity")"
    # Never overwrite an existing signing identity.
    mkdir "$identity"
    openssl req -new -x509 -newkey rsa:3072 -noenc -sha256 -days 1095 \
        -subj '/CN=monctl local releases' \
        -addext basicConstraints=critical,CA:FALSE \
        -addext keyUsage=critical,digitalSignature -addext extendedKeyUsage=codeSigning \
        -keyout "$key" -out "$cert" 2>/dev/null
    openssl x509 -in "$cert" -noout -fingerprint -sha256
    exit
fi
if [[ $# != 0 ]]; then echo "Usage: $0 [--init]" >&2; exit 2; fi
if [[ ! -r "$key" || ! -r "$cert" ]]; then
    echo "Missing signing identity. For first use run $0 --init." >&2; exit 1
fi
target=x86_64-pc-windows-gnullvm
out="${CARGO_TARGET_DIR:-target}"
mkdir -p "$out"
out=$(cd "$out" && pwd)
for bin in "$out"/llvm-mingw-*/bin; do
    if [[ -x "$bin/x86_64-w64-mingw32-clang" ]]; then export PATH="$bin:$PATH"; break; fi
done
export CARGO_TARGET_X86_64_PC_WINDOWS_GNULLVM_LINKER="${CARGO_TARGET_X86_64_PC_WINDOWS_GNULLVM_LINKER:-x86_64-w64-mingw32-clang}"
cargo build --locked --release --workspace --target "$target"
work=$(mktemp -d "$out/sign.XXXXXXXX")
trap 'rm -rf -- "$work"' EXIT
openssl x509 -in "$cert" -outform DER -out "$work/monctl.cer"
pin=$(shasum -a 256 "$work/monctl.cer" | cut -d' ' -f1)
sed "s/__CERT_SHA256__/$pin/" scripts/update-monctl.ps1 > "$work/update-monctl.ps1"
# Keep notices inside the signed guide so existing updaters verify them.
{ cat WINDOWS.txt; printf '\n'; cat LICENSE; printf '\n'; cat THIRD-PARTY-NOTICES.txt; } > "$work/WINDOWS.txt"
(
    cd "$work"
    for exe in monctl.exe monctl-gui.exe; do
        osslsigncode sign -certs "$cert" -key "$key" -h sha256 -n monctl \
            -in "$out/$target/release/$exe" -out "$exe"
        osslsigncode verify -CAfile "$cert" -require-leaf-hash "sha256:$pin" -in "$exe" > verify.log || {
            cat verify.log >&2; exit 1;
        }
    done
    # Bind names and entire signed files, including the PE certificate table.
    shasum -a 256 monctl.exe monctl-gui.exe WINDOWS.txt > manifest
    openssl cms -sign -binary -nodetach -md sha256 -nosmimecap -signer "$cert" \
        -inkey "$key" -in manifest -outform DER -out release.p7m
    openssl cms -verify -binary -inform DER -in release.p7m -CAfile "$cert" \
        -purpose any -out checked
    cmp manifest checked
    zip -q -X monctl-windows-x64.zip monctl.exe monctl-gui.exe WINDOWS.txt release.p7m
    unzip -tq monctl-windows-x64.zip
)
for file in monctl.cer update-monctl.ps1 monctl-windows-x64.zip; do
    mv "$work/$file" "$out/$file"
done
echo "Certificate SHA-256: $pin"
shasum -a 256 "$out/update-monctl.ps1"
