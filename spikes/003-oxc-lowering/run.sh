#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target}"
cargo build --quiet
rm -rf out
mkdir -p out
printf '{"type":"module"}\n' > out/package.json
"$CARGO_TARGET_DIR/debug/spike-oxc-lower" out runtime.ts StatusRow.tsx >/dev/null
grep -q 'h("li"' out/StatusRow.js || { echo "FAIL oxc did not lower JSX to h calls"; exit 1; }
! grep -q '<li' out/StatusRow.js || { echo "FAIL JSX leaked into emitted JS"; exit 1; }
! grep -q 'TreeItemState' out/StatusRow.js || { echo "FAIL types were not stripped"; exit 1; }
echo "PASS oxc lowered TSX to JS h() calls and stripped types"
node scripts/eval.mjs > out/eval-node.log
grep -q "^FAIL" out/eval-node.log && { cat out/eval-node.log; exit 1; }
echo "PASS Node runtime rendered the matrix (see out/cells)"
if [ -x "$HOME/.deno/bin/deno" ]; then
  "$HOME/.deno/bin/deno" run --allow-read --allow-write scripts/eval.mjs > out/eval-deno.log
  grep -q "^FAIL" out/eval-deno.log && { cat out/eval-deno.log; exit 1; }
  echo "PASS Deno runtime rendered the same matrix cells"
fi
if [ ! -d node_modules ]; then
  npm install --no-audit --no-fund >/dev/null 2>&1
fi
if ! npx oxlint --type-aware --type-check --deny-warnings StatusRow.tsx runtime.ts >/dev/null 2>&1; then
  echo "FAIL oxlint reported problems on StatusRow.tsx"
  exit 1
fi
echo "PASS oxlint --type-aware --type-check accepts the TSX (Node tooling)"
if ! npx tsrs -p . --noEmit >/dev/null 2>&1; then
  echo "FAIL tsrs rejected valid StatusRow.tsx"
  exit 1
fi
echo "PASS tsrs accepts StatusRow.tsx"
mkdir -p out/negative
cp runtime.ts out/negative/runtime.ts
sed 's/  { kind: "collapsed" },//' StatusRow.tsx > out/negative/StatusRowBroken.tsx
cat > out/negative/tsconfig.json <<'TSCFG'
{
  "compilerOptions": { "strict": true, "jsx": "react", "jsxFactory": "h", "target": "ES2020", "module": "commonjs", "skipLibCheck": true, "noEmit": true },
  "include": ["StatusRowBroken.tsx", "runtime.ts"]
}
TSCFG
if npx tsrs -p out/negative --noEmit >/dev/null 2>&1; then
  echo "FAIL tsrs accepted a variants list missing a kind"
  exit 1
fi
echo "PASS tsrs rejects missing variant kind"
for fixture in BadTransition BadName BadInitial; do
  if npx tsrs --ignoreConfig --strict --target es2020 --module commonjs --skipLibCheck --noEmit "type-negatives/$fixture.tsx" >/dev/null 2>&1; then
    echo "FAIL tsrs accepted type-negatives/$fixture.tsx"
    exit 1
  fi
done
echo "PASS tsrs rejects the builder negative fixtures"
echo "PASS oxc/rust toolchain spike complete"
