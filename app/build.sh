#!/usr/bin/env bash
# Builds dist/macos/HeyKeys.app for both kinds of Mac.
#   --quick builds only for this Mac. --test runs the tests instead.
#   The app has no certificate, so macOS wants Input Monitoring allowed again after every build that changed something.
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(dirname "$here")"
export PATH="$HOME/.cargo/bin:$PATH"
export CARGO_TARGET_DIR="$root/dist/rust"
export MACOSX_DEPLOYMENT_TARGET=12.0
command -v cargo > /dev/null || { echo 'Rust is required. Get it from https://rustup.rs.' >&2; exit 1; }
cd "$here"

quick=false
for argument in "$@"; do
    case "$argument" in
        --test) exec cargo test --locked ;;
        --quick) quick=true ;;
        *) echo "Unknown option: $argument" >&2; exit 2 ;;
    esac
done

if $quick; then
    cargo build --release --locked
    built=("$CARGO_TARGET_DIR/release/HeyKeys")
else
    targets=(aarch64-apple-darwin x86_64-apple-darwin)
    built=()
    for target in "${targets[@]}"; do
        [ -d "$(rustc --print sysroot)/lib/rustlib/$target/lib" ] || { echo "Run \"rustup target add $target\" once, then build again, or use --quick." >&2; exit 1; }
        built+=("$CARGO_TARGET_DIR/$target/release/HeyKeys")
    done
    cargo build --release --locked --target "${targets[0]}" --target "${targets[1]}"
fi

out="$root/dist/macos"
mkdir -p "$out"
stage="$(mktemp -d "$out/.build.XXXXXX")"
trap 'rm -rf "$stage"' EXIT
app="$stage/HeyKeys.app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
lipo -create "${built[@]}" -output "$app/Contents/MacOS/HeyKeys"
python3 "$root/tools/icon.py" "$app/Contents/Resources/HeyKeys.icns"
version="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"
cp Info.plist "$app/Contents/"
plutil -insert CFBundleShortVersionString -string "$version" "$app/Contents/Info.plist"
plutil -insert CFBundleVersion -string "$version" "$app/Contents/Info.plist"
# With the hardened runtime, no other program can put its code into HeyKeys to hear keys with the permission it was given.
codesign --sign - --options runtime "$app"
codesign --verify --strict "$app"

rm -rf "$out/HeyKeys.app"
mv "$app" "$out/"
ditto -c -k --keepParent "$out/HeyKeys.app" "$out/HeyKeys-macOS.zip" # What a release holds.
echo "$out/HeyKeys.app"
