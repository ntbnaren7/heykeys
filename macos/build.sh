#!/usr/bin/env bash
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
out="$root/dist/macos"
mkdir -p "$out"
stage="$(mktemp -d "$out/.build.XXXXXX")"
trap 'rm -rf "$stage"' EXIT
app="$stage/HeyClicks.app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources/Recordings"

cp "$root/macos/Info.plist" "$app/Contents/"
python3 "$root/tools/icon.py" "$app/Contents/Resources/HeyClicks.icns"
shopt -s nullglob
for recording in "$root"/library/modelled/*.heyclicks "$root"/library/recordings/*.heyclicks; do
    cp "$recording" "$app/Contents/Resources/Recordings/"
done

sdk="$(xcrun --sdk macosx --show-sdk-path)"
for arch in arm64 x86_64; do
    xcrun swiftc -swift-version 5 -O -sdk "$sdk" -target "$arch-apple-macos12.0" \
        "$root"/macos/*.swift -o "$stage/HeyClicks-$arch"
done
xcrun lipo -create "$stage/HeyClicks-arm64" "$stage/HeyClicks-x86_64" \
    -output "$app/Contents/MacOS/HeyClicks"
codesign --sign - "$app"
codesign --verify --strict "$app"

rm -rf "$out/HeyClicks.app"
mv "$app" "$out/"
echo "$out/HeyClicks.app"
