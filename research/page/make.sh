#!/bin/sh
# Writes the record, asks the prototype about it, builds index.html and tests it in Chromium.
# Needs Rust, Node, and Playwright installed globally with its Chromium. Takes about a minute.
set -e
cd "$(dirname "$0")"
(cd ../engine && cargo build --release)
node record.mjs
../engine/target/release/reference-engine page plain=lines/plain.tsv numbered=lines/numbered.tsv >nor.json
node build.mjs
NODE_PATH="$(npm root -g)" node test.mjs
