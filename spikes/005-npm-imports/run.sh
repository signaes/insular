#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target}"
cargo build --quiet --manifest-path ../003-oxc-lowering/Cargo.toml
lowerer="$CARGO_TARGET_DIR/debug/spike-oxc-lower"
rm -rf out
mkdir -p out
"$lowerer" out runtime.ts StatusRow.tsx >/dev/null
grep -q 'from "clsx"' out/StatusRow.js || { echo "FAIL npm import clsx not preserved in lowered JS"; exit 1; }
! grep -q 'node:' out/StatusRow.js || { echo "FAIL node builtin leaked into component JS"; exit 1; }
echo "PASS oxc lowered component keeping the clsx npm import"

"$lowerer" --check-imports StatusRow.tsx runtime.ts > out/imports.log
grep -q 'allowed imports in StatusRow.tsx: clsx, ./runtime' out/imports.log || { echo "FAIL import checker did not allow clsx"; exit 1; }
echo "PASS import boundary checker allows clsx and relative runtime import"
for fixture in BadNodeImport BadSideEffect; do
  if "$lowerer" --check-imports "type-negatives/$fixture.tsx" >/dev/null 2>&1; then
    echo "FAIL import boundary checker accepted $fixture"
    exit 1
  fi
  echo "PASS import boundary checker rejects $fixture"
done

node ../004-runtime-adapter/scripts/adapter.mjs --runtime both --job "$PWD/jobs/status-row.json" --out "$PWD/out" > out/adapter.log
grep -q "^FAIL" out/adapter.log && { cat out/adapter.log; exit 1; }
grep -q "byte-identical cells" out/adapter.log || { echo "FAIL runtime adapter did not diff node and deno"; exit 1; }
echo "PASS Node and Deno resolve clsx and render identical cells"

if [ ! -d node_modules ]; then npm install --no-audit --no-fund >/dev/null 2>&1; fi
if ! npx tsrs -p . --noEmit >/dev/null 2>&1; then
  echo "FAIL tsrs rejected StatusRow.tsx with npm import"
  exit 1
fi
echo "PASS tsrs resolves clsx types and accepts the component"
if ! npx oxlint --type-aware --type-check --deny-warnings StatusRow.tsx runtime.ts >/dev/null 2>&1; then
  echo "FAIL oxlint reported problems on StatusRow.tsx"
  exit 1
fi
echo "PASS oxlint --type-aware --type-check accepts the component with npm import"
echo "PASS npm imports spike complete"
