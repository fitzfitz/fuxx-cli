#!/usr/bin/env bash
# Build the Chromium plugin's release file (Browser 3): target/dist/fuxx-plugin-macos.zip, with the helper for both chips
# and its fuxx-plugin.conf. It is published in fuxx-dev/fuxx-chromium, not with the app: fuxx downloads it when somebody
# presses Enable Chromium. Its version is the workspace's, so it says which fuxx it came from.
# Usage: scripts/bundle-chromium-plugin.sh
set -euo pipefail
cd "$(dirname "$0")/.."

version=$(cargo pkgid fuxx-chromium | sed 's/.*[#@]//')
# The app's floor (scripts/bundle-mac.sh).
export MACOSX_DEPLOYMENT_TARGET=11.0
# It is published: the paths of whoever builds it stay out of the program.
export RUSTFLAGS="${RUSTFLAGS:-} --remap-path-prefix=$HOME=/build"
targets=(aarch64-apple-darwin x86_64-apple-darwin)
# Asked of the rustc this cargo uses, before anything is built: a Homebrew Rust earlier on PATH has only its own target.
for target in "${targets[@]}"; do
    [[ -d "$(rustc --print sysroot)/lib/rustlib/$target" ]] || {
        echo "missing Rust target $target for $(command -v rustc): rustup target add $target, with ~/.cargo/bin first on PATH" >&2
        exit 1
    }
done
slices=()
for target in "${targets[@]}"; do
    cargo build --release -p fuxx-chromium --target "$target"
    slices+=("target/$target/release/fuxx-chromium")
done

stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
lipo -create -output "$stage/fuxx-chromium" "${slices[@]}"
strip "$stage/fuxx-chromium"
codesign --force --sign - "$stage/fuxx-chromium"
cat > "$stage/fuxx-plugin.conf" <<CONF
# Chromium for fuxx's browser tabs. fuxx runs the helper while a tab uses it; no terminal does.
format      = 2
id          = chromium
name        = Chromium
version     = $version
description = Browser tabs on Chromium: your installed Chrome or Edge, or one it downloads from Google.
engine      = fuxx-chromium
CONF
cp LICENSE* "$stage/"

mkdir -p target/dist
out="$PWD/target/dist/fuxx-plugin-macos.zip"
rm -f "$out"
(cd "$stage" && zip -q -X -r "$out" .)
echo "$out"
