#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target}"
cargo build --quiet --manifest-path ../003-oxc-lowering/Cargo.toml
# Build the component manifest from card 0145 (type check runs when TSRS_BIN/tsrs is available)
(cd ../010-component-model && CARGO_TARGET_DIR="$CARGO_TARGET_DIR" node scripts/build-model.mjs > /dev/null)
rm -rf out && mkdir -p out
node scripts/matrix.mjs --model ../010-component-model --out out/node > out/node.log
node scripts/verify-matrix.mjs out/node > out/verify-node.log
grep -q "^FAIL" out/verify-node.log && { cat out/verify-node.log; exit 1; }
cat out/verify-node.log | sed 's/^/node: /'
cp out/node/matrix.json out/matrix-node-1.json
node scripts/matrix.mjs --model ../010-component-model --out out/node > /dev/null
cmp -s out/node/matrix.json out/matrix-node-1.json || { echo "FAIL matrix is not deterministic across Node runs"; exit 1; }
echo "PASS Node matrix generation is byte-deterministic"
if [ -x "$HOME/.deno/bin/deno" ]; then
  "$HOME/.deno/bin/deno" run --allow-read --allow-write scripts/matrix.mjs --model ../010-component-model --out out/deno > /dev/null
  python3 - <<'PY'
import json, pathlib
a = json.loads(pathlib.Path("out/node/matrix.json").read_text())
b = json.loads(pathlib.Path("out/deno/matrix.json").read_text())
assert [c["sha256"] for comp in a["components"] for c in comp["cells"]] == [c["sha256"] for comp in b["components"] for c in comp["cells"]]
PY
  echo "PASS Deno matrix generation produces identical cell hashes"
  cmp -s out/node/index.html out/deno/index.html || { echo "FAIL gallery differs between runtimes"; exit 1; }
  echo "PASS gallery is byte-identical across Node and Deno"
fi
echo "PASS matrix generator spike complete"
