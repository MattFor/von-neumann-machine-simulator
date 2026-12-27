#!/bin/sh
# Builds the page into target/web: index.html, and the rest in a folder named after its content,
# which a server may cache for good.
set -eu
cd "$(dirname "$0")/.."

version=$(sed -n '/^name = "wasm-bindgen"$/{n;s/version = "\(.*\)"/\1/p;}' Cargo.lock)
[ "$(wasm-bindgen --version 2>/dev/null)" = "wasm-bindgen $version" ] || {
    echo "needs: cargo install wasm-bindgen-cli --version $version --locked" >&2
    exit 1
}

# Small rather than fast: it is downloaded by every visitor.
CARGO_PROFILE_RELEASE_OPT_LEVEL=s CARGO_PROFILE_RELEASE_LTO=fat CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1 \
    CARGO_PROFILE_RELEASE_PANIC=abort CARGO_PROFILE_RELEASE_STRIP=true \
    cargo build --release --locked --target wasm32-unknown-unknown

built=${CARGO_TARGET_DIR:-target}/wasm32-unknown-unknown/release
out=target/web
rm -rf "$out"
mkdir -p "$out/build"
wasm-bindgen --target web --no-typescript --out-name simulator --out-dir "$out/build" \
    "$built/von-neumann-machine-simulator.wasm"
cp web/start.js "$out/build/"

build=$(cat "$out"/build/* | sha256sum | cut -c1-12)
mv "$out/build" "$out/$build"
size=$(wc -c < "$out/$build/simulator_bg.wasm")
sed "s/BUILD/$build/; s/SIZE/$size/" web/index.html > "$out/index.html"

# Next to the originals, for a server that sends them as they are.
if command -v brotli > /dev/null; then
    brotli -f -q 11 "$out/$build"/*
fi

ls -l "$out/$build"
