#!/usr/bin/env bash
set -euo pipefail

repo_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$repo_dir"

cargo test --manifest-path snap-fit-generator-src/Cargo.toml
cargo test --manifest-path geometry-selector-src/Cargo.toml
cargo build --release --target wasm32-unknown-unknown --manifest-path snap-fit-generator-src/Cargo.toml
cargo build --release --target wasm32-unknown-unknown --manifest-path geometry-selector-src/Cargo.toml
wasm-tools component new snap-fit-generator-src/target/wasm32-unknown-unknown/release/snap_fit_generator.wasm \
  -o snap-fit-generator/snap-fit-generator.wasm
wasm-tools component new geometry-selector-src/target/wasm32-unknown-unknown/release/geometry_selector.wasm \
  -o geometry-selector/geometry-selector.wasm
python3 scripts/package.py snap-fit-generator dist/snap-fit-generator.zip
python3 scripts/package.py geometry-selector dist/geometry-selector.zip

if command -v solidcraft-cli >/dev/null 2>&1; then
  solidcraft-cli plugin check dist/snap-fit-generator.zip
  solidcraft-cli plugin check dist/geometry-selector.zip
  solidcraft-cli plugin test snap-fit-generator --require-cases
  solidcraft-cli plugin test geometry-selector --require-cases
fi
