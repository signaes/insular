#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target}"
cargo build --quiet
cargo build --quiet --manifest-path ../003-oxc-lowering/Cargo.toml
lowerer="$CARGO_TARGET_DIR/debug/spike-oxc-lower"
helper="$CARGO_TARGET_DIR/debug/spike-interop"

rm -rf out
mkdir -p out out/linked out/islands
"$lowerer" out components/runtime.ts components/type-tag.tsx components/badge-card.tsx components/counter-card.tsx >/dev/null
cp scripts/insular-runtime.js out/insular-runtime.js
"$helper" html-to-view components/rule.html out/rule.html.js >/dev/null
node scripts/compile-links.mjs > out/compile.log
grep -q "linked ../components/counter-card.tsx -> ./counter-card.html" out/compile.log || { echo "FAIL link compile log"; cat out/compile.log; exit 1; }
grep -q "{{ label }}" out/linked/counter-card.html || { echo "FAIL generated component template lost prop interpolations"; exit 1; }
echo "PASS link tag compiled TSX component to an Insular HTML template with prop interpolations"
"$helper" render-html out/linked/parent.html > out/parent-rendered.html
grep -q 'data-insular-island="tree"' out/parent-rendered.html || { echo "FAIL rendered parent missing island stamp"; cat out/parent-rendered.html; exit 1; }
node scripts/verify-interop.mjs out/parent-rendered.html
if [ -x "$HOME/.deno/bin/deno" ]; then
  "$HOME/.deno/bin/deno" run --allow-read scripts/verify-interop.mjs out/parent-rendered.html > out/verify-deno.log
  grep -q "^FAIL" out/verify-deno.log && { cat out/verify-deno.log; exit 1; }
  echo "PASS interop verification also runs under Deno"
fi
echo "PASS component interop spike complete"
