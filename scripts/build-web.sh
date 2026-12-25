#!/usr/bin/env sh
set -eu
cd "$(dirname "$0")/.."

bindgen=${WASM_BINDGEN:-wasm-bindgen}
version=$(awk '/^name = "wasm-bindgen"$/{getline; gsub(/"/, "", $3); print $3; exit}' Cargo.lock)
if [ "$("$bindgen" --version 2>/dev/null || true)" != "wasm-bindgen $version" ]; then
    echo "Install the matching CLI: cargo install --locked wasm-bindgen-cli --version $version" >&2
    exit 1
fi

if [ "${1:-}" != "--wasm-only" ]; then
    npm --prefix web ci --no-audit --no-fund
    npm --prefix web run build
fi

for renderer in webgpu webgl2; do
    cargo build --locked -p eye --bin eye --release --target wasm32-unknown-unknown \
        --target-dir target --features "$renderer"
    "$bindgen" --target web --no-typescript --remove-name-section --out-name eye \
        --out-dir "target/eye-web/$renderer" target/wasm32-unknown-unknown/release/eye.wasm
    for file in eye.js eye_bg.wasm; do
        gzip -c "target/eye-web/$renderer/$file" > "target/eye-web/$renderer/$file.gz"
    done
done
