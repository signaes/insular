#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
rm -rf out
mkdir -p out
tsc --strict --jsx react --jsxFactory h --module commonjs --target es2020 --skipLibCheck --outDir out StatusRow.tsx runtime.ts
if [ ! -f out/StatusRow.js ]; then echo "FAIL tsc emitted nothing"; exit 1; fi
node scripts/render.cjs
# prove the variant coverage assertion fails when a variant is missing
mkdir -p out/negative
cp runtime.ts out/negative/runtime.ts
sed 's/  { kind: "collapsed" },//' StatusRow.tsx > out/negative/StatusRowBroken.tsx
if tsc --strict --jsx react --jsxFactory h --module commonjs --target es2020 --skipLibCheck --noEmit out/negative/StatusRowBroken.tsx out/negative/runtime.ts 2>/dev/null; then
  echo "FAIL type check accepted a variants list missing a kind"
  exit 1
fi
echo "PASS missing variant kind is rejected by the type check"
echo "PASS TSX lowering spike complete"
