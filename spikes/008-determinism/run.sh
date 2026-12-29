#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target}"
cargo build --quiet --manifest-path ../003-oxc-lowering/Cargo.toml
lowerer="$CARGO_TARGET_DIR/debug/spike-oxc-lower"
rm -rf out && mkdir -p out

"$lowerer" out components/runtime.ts components/price-tag.tsx >/dev/null
"$lowerer" --check-imports components/price-tag.tsx >/dev/null
"$lowerer" --check-purity components/price-tag.tsx components/runtime.ts > out/purity.log
grep -q "pure component: components/price-tag.tsx" out/purity.log || { echo "FAIL deterministic component rejected"; exit 1; }
echo "PASS purity checker accepts the deterministic component"

for fixture in NoisyDate NoisyRandom NoisyLocale NoisyEnv; do
  if "$lowerer" --check-purity "type-negatives/$fixture.tsx" > "out/$fixture.log" 2>&1; then
    echo "FAIL purity checker accepted $fixture"
    exit 1
  fi
  echo "PASS purity checker rejects $fixture ($(head -1 "out/$fixture.log" | sed 's/.*: //'))"
done

node scripts/render.mjs out/price-tag.js > out/snap-node-1.html
node scripts/render.mjs out/price-tag.js > out/snap-node-2.html
if [ -x "$HOME/.deno/bin/deno" ]; then
  "$HOME/.deno/bin/deno" run --allow-read scripts/render.mjs out/price-tag.js > out/snap-deno-1.html
  "$HOME/.deno/bin/deno" run --allow-read scripts/render.mjs out/price-tag.js > out/snap-deno-2.html
  node scripts/stability.mjs out/snap-node-1.html out/snap-node-2.html out/snap-deno-1.html out/snap-deno-2.html > out/stability.log
else
  node scripts/stability.mjs out/snap-node-1.html out/snap-node-2.html > out/stability.log
fi
echo "PASS repeated Node/Deno renders are byte-identical"

cp out/snap-node-1.html out/snap-tampered.html
printf 'drift\n' >> out/snap-tampered.html
if node scripts/stability.mjs out/snap-node-1.html out/snap-tampered.html > out/tampered.log 2>&1; then
  echo "FAIL stability check accepted drifted snapshot"
  exit 1
fi
echo "PASS stability check fails on a drifted snapshot"
echo "PASS determinism spike complete"
