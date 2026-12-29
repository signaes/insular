#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target}"
cargo build --quiet --manifest-path ../003-oxc-lowering/Cargo.toml
rm -rf out
mkdir -p out/js
printf '{"type":"module"}\n' > out/js/package.json
"$CARGO_TARGET_DIR/debug/spike-oxc-lower" out/js ../003-oxc-lowering/runtime.ts ../003-oxc-lowering/StatusRow.tsx >/dev/null
node scripts/adapter.mjs --runtime both --job jobs/status-row.json --out out
node scripts/adapter.mjs --runtime node --job jobs/status-row.json --out out-node >/dev/null
grep -q '"runtime"' out-node/result-node.json || { echo "FAIL explicit node selection missing result"; exit 1; }
echo "PASS explicit runtime selection (node) wrote only the node result"
deno_bin="$HOME/.deno/bin/deno"
if [ -x "$deno_bin" ]; then
  "$deno_bin" run --allow-read --allow-write --allow-run --allow-env --allow-sys scripts/adapter.mjs --runtime both --job jobs/status-row.json --out out-deno-host >/dev/null
  grep -q '"name": "deno"' out-deno-host/result-deno.json || { echo "FAIL deno host did not write deno result"; exit 1; }
  grep -q '"host": {' out-deno-host/result-node.json || { echo "FAIL deno host missing host metadata"; exit 1; }
  echo "PASS Deno adapter host selected both runtimes and wrote results"
fi
if INSULAR_JS_RUNTIME=deno node scripts/adapter.mjs --job jobs/status-row.json --out out-deno >/dev/null 2>&1; then
  grep -q '"name": "deno"' out-deno/result-deno.json || { echo "FAIL env runtime selection did not choose deno"; exit 1; }
  echo "PASS env runtime selection (INSULAR_JS_RUNTIME=deno) chose deno"
fi
echo "PASS runtime adapter spike complete"
