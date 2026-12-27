#!/usr/bin/env bash
# Reproducible WASM build (nightly + build-std, panic=immediate-abort, no location detail).
set -euo pipefail
cd "$(dirname "$0")/.."
export RUSTUP_TOOLCHAIN="${RUSTUP_TOOLCHAIN:-nightly-2026-11-08}"
export CARGO_UNSTABLE_BUILD_STD=std
export RUSTFLAGS="${RUSTFLAGS:--Zunstable-options -Cpanic=immediate-abort -Z location-detail=none}"
wasm-pack build crates/wasm --target web --release --out-dir ../../web/src/wasm --out-name virazh
