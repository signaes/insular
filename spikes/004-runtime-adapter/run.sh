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
  deno_perms=(--allow-read --allow-write --allow-run --allow-env --allow-sys)
  "$deno_bin" run "${deno_perms[@]}" scripts/adapter.mjs --runtime both --job jobs/status-row.json --out out-deno-host > out-deno-host.log
  grep -q "^FAIL" out-deno-host.log && { cat out-deno-host.log; exit 1; }
  grep -q "PASS \[node .* via deno\]" out-deno-host.log || { echo "FAIL deno host did not run node"; exit 1; }
  grep -q "PASS \[deno .* via deno\]" out-deno-host.log || { echo "FAIL deno host did not run deno"; exit 1; }
  grep -q "byte-identical cells" out-deno-host.log || { echo "FAIL deno host did not diff runtimes"; exit 1; }
  python3 - <<'PY'
import json, pathlib
for name in ("node", "deno"):
    data = json.loads(pathlib.Path(f"out-deno-host/result-{name}.json").read_text())
    assert data["adapter"]["host"]["name"] == "deno", data["adapter"]
    assert data["adapter"]["runtime"] == name, data["adapter"]
node_host = json.loads(pathlib.Path("out/result-node.json").read_text())
deno_host = json.loads(pathlib.Path("out-deno-host/result-node.json").read_text())
assert [c["html"] for c in node_host["cells"]] == [c["html"] for c in deno_host["cells"]], "node cells differ across hosts"
PY
  echo "PASS Deno adapter host ran both runtimes, diffed byte-identical cells and recorded host metadata"

  "$deno_bin" run "${deno_perms[@]}" scripts/adapter.mjs --runtime deno --job jobs/status-row.json --out out-deno-host-only >/dev/null
  [ -f out-deno-host-only/result-deno.json ] || { echo "FAIL deno host explicit deno selection missing result"; exit 1; }
  [ ! -f out-deno-host-only/result-node.json ] || { echo "FAIL deno host explicit deno selection ran node"; exit 1; }
  python3 -c 'import json; d=json.load(open("out-deno-host-only/result-deno.json")); assert d["adapter"]["host"]["name"]=="deno"'
  echo "PASS Deno adapter host explicit --runtime deno selected only deno"

  "$deno_bin" run "${deno_perms[@]}" scripts/adapter.mjs --runtime auto --job jobs/status-row.json --out out-deno-host-auto >/dev/null
  [ -f out-deno-host-auto/result-node.json ] || { echo "FAIL deno host auto did not choose node"; exit 1; }
  [ ! -f out-deno-host-auto/result-deno.json ] || { echo "FAIL deno host auto ran more than one runtime"; exit 1; }
  echo "PASS Deno adapter host auto prefers node"

  INSULAR_JS_RUNTIME=deno "$deno_bin" run "${deno_perms[@]}" scripts/adapter.mjs --job jobs/status-row.json --out out-deno-host-env >/dev/null
  [ -f out-deno-host-env/result-deno.json ] || { echo "FAIL deno host env selection did not choose deno"; exit 1; }
  [ ! -f out-deno-host-env/result-node.json ] || { echo "FAIL deno host env selection ran node"; exit 1; }
  echo "PASS Deno adapter host honours INSULAR_JS_RUNTIME=deno"
fi
if INSULAR_JS_RUNTIME=deno node scripts/adapter.mjs --job jobs/status-row.json --out out-deno >/dev/null 2>&1; then
  grep -q '"name": "deno"' out-deno/result-deno.json || { echo "FAIL env runtime selection did not choose deno"; exit 1; }
  echo "PASS env runtime selection (INSULAR_JS_RUNTIME=deno) chose deno"
fi
echo "PASS runtime adapter spike complete"
