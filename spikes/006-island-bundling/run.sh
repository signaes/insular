#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target}"
cargo build --quiet --manifest-path ../003-oxc-lowering/Cargo.toml
lowerer="$CARGO_TARGET_DIR/debug/spike-oxc-lower"

rm -rf out
mkdir -p out
if [ ! -d node_modules ]; then npm install --no-audit --no-fund >/dev/null 2>&1; fi

"$lowerer" --check-imports island/entry.ts island/helpers.ts >/dev/null
if "$lowerer" --check-imports island/bad-node.ts >/dev/null 2>&1; then
  echo "FAIL import boundary accepted island/bad-node.ts"
  exit 1
fi
echo "PASS import boundary checker accepts island modules and rejects node built-in"

node scripts/bundle.mjs > out/bundle.log
node scripts/verify.mjs > out/verify.log
grep -q "^FAIL" out/verify.log && { cat out/verify.log; exit 1; }
grep -q "^PASS size within budget" out/verify.log || { echo "FAIL size budget check missing"; exit 1; }
echo "PASS Rolldown bundled the island with clsx and tree-shaking"
sha1=$(python3 -c 'import json; m=json.load(open("out/manifest.json")); print(m["files"][0]["sha256"], m["entry"])')
node scripts/bundle.mjs > /dev/null
node scripts/verify.mjs > /dev/null
sha2=$(python3 -c 'import json; m=json.load(open("out/manifest.json")); print(m["files"][0]["sha256"], m["entry"])')
[ "$sha1" = "$sha2" ] || { echo "FAIL bundle output is not deterministic"; exit 1; }
python3 - <<'PY'
import json, pathlib
m = json.loads(pathlib.Path("out/manifest.json").read_text())
assert m["bundler"] == "rolldown"
assert len(m["files"]) == 2  # script + sourcemap
assert m["files"][0]["type"] == "script"
assert m["files"][1]["file"].endswith(".map")
PY
echo "PASS bundle is byte-deterministic with hashed filename, sourcemap and manifest"
echo "PASS island bundling spike complete"
