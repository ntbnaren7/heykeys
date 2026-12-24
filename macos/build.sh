#!/usr/bin/env bash
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
out="$root/dist/macos"
mkdir -p "$out"
stage="$(mktemp -d "$out/.build.XXXXXX")"
trap 'rm -rf "$stage"' EXIT
app="$stage/HeyKeys.app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources/Recordings"

cp "$root/macos/Info.plist" "$app/Contents/"
python3 "$root/tools/icon.py" "$app/Contents/Resources/HeyKeys.icns"
shopt -s nullglob
for recording in "$root"/library/modelled/*.heykeys "$root"/library/recordings/*.heykeys; do
    cp "$recording" "$app/Contents/Resources/Recordings/"
done

sdk="$(xcrun --sdk macosx --show-sdk-path)"
for arch in arm64 x86_64; do
    xcrun swiftc -swift-version 5 -O -sdk "$sdk" -target "$arch-apple-macos12.0" \
        "$root"/macos/*.swift -o "$stage/HeyKeys-$arch"
done
xcrun lipo -create "$stage/HeyKeys-arm64" "$stage/HeyKeys-x86_64" \
    -output "$app/Contents/MacOS/HeyKeys"
codesign --sign - "$app"
codesign --verify --strict "$app"

rm -rf "$out/HeyKeys.app"
mv "$app" "$out/"
echo "$out/HeyKeys.app"
