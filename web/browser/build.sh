#!/bin/sh
set -eu
cd "$(dirname "$0")"
cargo build --locked --release --target wasm32-unknown-unknown
rm -rf site
mkdir -p site/pkg
wasm-bindgen --target web --out-dir site/pkg target/wasm32-unknown-unknown/release/striker_slate_browser.wasm
cp index.html arena.css arena.js worker.js site/
touch site/.nojekyll
