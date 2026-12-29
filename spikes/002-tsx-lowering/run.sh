#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
rm -rf out
mkdir -p out
tsc --ignoreConfig --strict --jsx react --jsxFactory h --module commonjs --target es2020 --skipLibCheck --outDir out StatusRow.tsx runtime.ts
if [ ! -f out/StatusRow.js ]; then echo "FAIL tsc emitted nothing"; exit 1; fi
node scripts/render.cjs
# prove the variant coverage assertion fails when a variant is missing
mkdir -p out/negative
cp runtime.ts out/negative/runtime.ts
sed 's/  { kind: "collapsed" },//' StatusRow.tsx > out/negative/StatusRowBroken.tsx
cat > out/negative/tsconfig.json <<'TSCFG'
{
  "compilerOptions": { "strict": true, "jsx": "react", "jsxFactory": "h", "target": "ES2020", "module": "commonjs", "skipLibCheck": true, "noEmit": true },
  "include": ["StatusRowBroken.tsx", "runtime.ts"]
}
TSCFG
if tsc --ignoreConfig --strict --jsx react --jsxFactory h --module commonjs --target es2020 --skipLibCheck --noEmit out/negative/StatusRowBroken.tsx out/negative/runtime.ts 2>/dev/null; then
  echo "FAIL type check accepted a variants list missing a kind"
  exit 1
fi
echo "PASS missing variant kind is rejected by the type check"

# tsrs 7.1 type check parity with tsc
if ! npx tsrs -p . --noEmit >/dev/null 2>&1; then
  echo "FAIL tsrs rejected valid StatusRow.tsx"
  exit 1
fi
echo "PASS tsrs accepts StatusRow.tsx"
if npx tsrs -p out/negative --noEmit >/dev/null 2>&1; then
  echo "FAIL tsrs accepted a variants list missing a kind"
  exit 1
fi
tsrs_err=$(npx tsrs -p out/negative --noEmit 2>&1 | grep -c "TS2322" || true)
[ "$tsrs_err" -ge 1 ] || { echo "FAIL tsrs missing TS2322 coverage diagnostic"; exit 1; }
echo "PASS tsrs rejects missing variant kind with TS2322"

# oxlint (oxc parser) with type-aware rules sharing tsrs type information
if ! npx oxlint --type-aware --type-check --deny-warnings StatusRow.tsx runtime.ts >/dev/null 2>&1; then
  echo "FAIL oxlint reported problems on StatusRow.tsx"
  exit 1
fi
echo "PASS oxlint --type-aware --type-check parses TSX and reports no problems"
mkdir -p out/lint-negative
printf 'const unused = 1;\n' > out/lint-negative/bad.ts
if npx oxlint --deny-warnings out/lint-negative/bad.ts >/dev/null 2>&1; then
  echo "FAIL oxlint accepted unused variable fixture"
  exit 1
fi
echo "PASS oxlint rejects a lint violation"

# builder type checks reject invalid components
for fixture in BadTransition BadName BadInitial; do
  if npx tsc --ignoreConfig --strict --target es2020 --module commonjs --skipLibCheck --noEmit "type-negatives/$fixture.tsx" >/dev/null 2>&1; then
    echo "FAIL tsc accepted type-negatives/$fixture.tsx"
    exit 1
  fi
  if npx tsrs --ignoreConfig --strict --target es2020 --module commonjs --skipLibCheck --noEmit "type-negatives/$fixture.tsx" >/dev/null 2>&1; then
    echo "FAIL tsrs accepted type-negatives/$fixture.tsx"
    exit 1
  fi
  echo "PASS tsc and tsrs reject type-negatives/$fixture.tsx"
done


echo "PASS TSX lowering spike complete"
