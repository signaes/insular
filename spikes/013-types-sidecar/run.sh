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
cargo build --quiet --manifest-path ../007-component-interop/Cargo.toml
lowerer="$CARGO_TARGET_DIR/debug/spike-oxc-lower"
helper="$CARGO_TARGET_DIR/debug/spike-interop"
rm -rf out && mkdir -p out

"$lowerer" --props-metadata components/type-tag.types.ts > out/type-tag.props.json
grep -q '"name":"label","optional":false,"type":"string"' out/type-tag.props.json || { echo "FAIL metadata missing label"; cat out/type-tag.props.json; exit 1; }
grep -q '"name":"tone","optional":true' out/type-tag.props.json || { echo "FAIL metadata missing optional tone"; cat out/type-tag.props.json; exit 1; }
echo "PASS oxc extracted props metadata from type-tag.types.ts"

node scripts/check-fixture.mjs out/type-tag.props.json fixtures/good.json > out/fixture-good.log
for fixture in bad-missing bad-unknown bad-tone; do
  if node scripts/check-fixture.mjs out/type-tag.props.json "fixtures/$fixture.json" > "out/fixture-$fixture.log" 2>&1; then
    echo "FAIL fixture $fixture was accepted"
    exit 1
  fi
done
echo "PASS fixture validation accepts good presets and rejects missing/unknown/bad-union props"

node scripts/check-template.mjs out/type-tag.props.json components/parent-good.html type-tag > out/template-good.log
for template in parent-bad-missing parent-bad-unknown parent-bad-tone; do
  if node scripts/check-template.mjs out/type-tag.props.json "components/$template.html" type-tag > "out/$template.log" 2>&1; then
    echo "FAIL template $template was accepted"
    exit 1
  fi
done
grep -q "missing required prop \`label\`" out/parent-bad-missing.log || { echo "FAIL missing-prop diagnostic"; cat out/parent-bad-missing.log; exit 1; }
grep -q "unknown prop \`size\`" out/parent-bad-unknown.log || { echo "FAIL unknown-prop diagnostic"; cat out/parent-bad-unknown.log; exit 1; }
grep -q "must be one of neutral, accent" out/parent-bad-tone.log || { echo "FAIL union diagnostic"; cat out/parent-bad-tone.log; exit 1; }
echo "PASS template prop checking accepts valid usage and rejects missing/unknown/union values"

"$helper" render-html components/parent-good.html > out/parent-rendered.html
grep -q 'data-tone="accent"' out/parent-rendered.html && grep -q '>Novo<' out/parent-rendered.html || { echo "FAIL rendered parent"; cat out/parent-rendered.html; exit 1; }
echo "PASS HTML template renders the component with declared props"

"$lowerer" out components/badge.tsx >/dev/null
"$helper" html-to-view components/type-tag.html out/type-tag.html.js >/dev/null
ls out/badge.js out/type-tag.html.js >/dev/null
"$tsrs_bin" -p . --noEmit > out/tsrs-good.log 2>&1 || { echo "FAIL tsrs rejected valid TSX import props"; cat out/tsrs-good.log; exit 1; }
echo "PASS tsrs accepts <TypeTag label=\"Novo\" tone=\"accent\" /> through the sidecar declaration"
if "$tsrs_bin" --ignoreConfig --strict --jsx react --jsxFactory h --allowArbitraryExtensions --target es2020 --module commonjs --skipLibCheck --noEmit type-negatives/BadProps.tsx > out/tsrs-bad.log 2>&1; then
  echo "FAIL tsrs accepted invalid Tag props"
  exit 1
fi
grep -q "TS2322\|TS2820\|not assignable" out/tsrs-bad.log || { echo "FAIL invalid prop error missing"; cat out/tsrs-bad.log; exit 1; }
echo "PASS tsrs rejects invalid <TypeTag label={123} tone=\"loud\" /> via the sidecar types"
echo "PASS types sidecar spike complete"
