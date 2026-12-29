#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target}"
cargo build --quiet --manifest-path ../003-oxc-lowering/Cargo.toml
node scripts/build-model.mjs > out-run.log 2>&1 || { cat out-run.log; exit 1; }
cat out-run.log
grep -q "^PASS oxc lowered" out-run.log || { echo "FAIL lowering stage"; exit 1; }
grep -q "^PASS import boundary" out-run.log || { echo "FAIL import stage"; exit 1; }
grep -q "^PASS purity" out-run.log || { echo "FAIL purity stage"; exit 1; }
grep -q "^PASS component lint" out-run.log || { echo "FAIL lint stage"; exit 1; }
cp out/components.json .components.first.json
node scripts/verify.mjs
node scripts/build-model.mjs > /dev/null 2>&1
cmp -s out/components.json .components.first.json || { echo "FAIL manifest is not deterministic"; exit 1; }
echo "PASS manifest is byte-deterministic"
echo "PASS component model prototype complete"
rm -f out-run.log .components.first.json
