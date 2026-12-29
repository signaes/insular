#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target}"
cargo build --quiet --manifest-path ../003-oxc-lowering/Cargo.toml
if [ ! -d node_modules ]; then npm install --no-audit --no-fund >/dev/null 2>&1; fi
node --check baseline/handwritten.js
node scripts/build-pilot.mjs > out-build.log 2>&1 || { cat out-build.log; exit 1; }
cat out-build.log
node scripts/verify-pilot.mjs
echo "PASS bookmark manager pilot complete"
rm -f out-build.log
