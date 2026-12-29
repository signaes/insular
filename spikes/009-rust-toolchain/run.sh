#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target}"
tsrs_bin="${TSRS_BIN:-$(command -v tsrs || true)}"
if [ -z "$tsrs_bin" ] || [ ! -x "$tsrs_bin" ]; then
  echo "tsrs_cli binary not found; install with: cargo install tsrs_cli --version 7.1.0 --locked"
  exit 1
fi
cargo build --quiet --manifest-path ../003-oxc-lowering/Cargo.toml
lowerer="$CARGO_TARGET_DIR/debug/spike-oxc-lower"
rm -rf out && mkdir -p out

# Rust type check (tsrs_cli)
"$tsrs_bin" --version > out/tsrs-version.txt
"$tsrs_bin" -p . --noEmit > out/tsrs-valid.log 2>&1 || { echo "FAIL tsrs_cli rejected valid component"; cat out/tsrs-valid.log; exit 1; }
echo "PASS tsrs_cli ($(head -1 out/tsrs-version.txt)) accepts the valid component"

for fixture in BadMissingVariant BadTransition BadName BadInitial; do
  if "$tsrs_bin" --ignoreConfig --strict --jsx react --jsxFactory h --target es2020 --module commonjs --skipLibCheck --noEmit "type-negatives/$fixture.tsx" > "out/$fixture.log" 2>&1; then
    echo "FAIL tsrs_cli accepted type-negatives/$fixture.tsx"
    exit 1
  fi
  echo "PASS tsrs_cli rejects type-negatives/$fixture.tsx ($(head -1 "out/$fixture.log" | sed 's/.*error //;s/:.*//' | head -c 24))"
done
grep -q "TS2322" out/BadMissingVariant.log || { echo "FAIL BadMissingVariant did not report TS2322"; cat out/BadMissingVariant.log; exit 1; }
echo "PASS tsrs_cli reports TS2322 for a variants list missing a kind"

# Rust component lint (oxc_parser visitor)
"$lowerer" --lint-components components/counter-card.tsx > out/lint-valid.log
grep -q "component lint ok: components/counter-card.tsx" out/lint-valid.log || { echo "FAIL lint rejected valid component"; cat out/lint-valid.log; exit 1; }
echo "PASS oxc component lint accepts the valid component"

for fixture in BadSalt BadHook BadBridge; do
  if "$lowerer" --lint-components "lint-negatives/$fixture.tsx" > "out/$fixture.log" 2>&1; then
    echo "FAIL component lint accepted lint-negatives/$fixture.tsx"
    exit 1
  fi
  echo "PASS oxc component lint rejects $fixture ($(head -1 "out/$fixture.log" | sed 's/.*: //' | head -c 70))"
done
grep -q "salt click action \`missing\` is not declared" out/BadSalt.log || { echo "FAIL BadSalt diagnostic"; cat out/BadSalt.log; exit 1; }
grep -q "hook \`useState\` is not allowed" out/BadHook.log || { echo "FAIL BadHook diagnostic"; cat out/BadHook.log; exit 1; }
grep -q "unknown bridge swap \`bogus\`" out/BadBridge.log || { echo "FAIL BadBridge diagnostic"; cat out/BadBridge.log; exit 1; }
echo "PASS component lint diagnostics name the offending salt action, hook and bridge value"
echo "PASS rust toolchain spike complete"
