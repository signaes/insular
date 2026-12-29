#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
binary="../../target/debug/insular"
if [ ! -x "$binary" ]; then
  echo "FAIL missing insular binary at $binary" >&2
  exit 1
fi
python3 scripts/generate.py >/dev/null
"$binary" test --update ./components >/dev/null
"$binary" test --verify ./components >/dev/null
python3 scripts/gallery.py
tests=components/tests/status-row
grep -q 'tree-item--closed' "$tests/default__collapsed.snapshot.html" || { echo "FAIL collapsed class missing"; exit 1; }
grep -q 'tree-item--open' "$tests/default__expanded.snapshot.html" || { echo "FAIL expanded class missing"; exit 1; }
grep -q 'aria-expanded="false"' "$tests/default__collapsed.snapshot.html" || { echo "FAIL aria-expanded false missing"; exit 1; }
grep -q 'aria-expanded="true"' "$tests/default__expanded.snapshot.html" || { echo "FAIL aria-expanded true missing"; exit 1; }
grep -q 'Aprox. 90cm' "$tests/default__expanded.snapshot.html" || { echo "FAIL leaf text missing"; exit 1; }
! grep -q 'tree-leaf' "$tests/empty__expanded.snapshot.html" || { echo "FAIL empty fixture rendered leaves"; exit 1; }
expected=$(python3 -c 'import json; m=json.load(open("matrix.json")); print(len(m["variants"])*len(m["fixtures"]))')
count=$(ls "$tests"/*.snapshot.html | wc -l | tr -d ' ')
[ "$count" = "$expected" ] || { echo "FAIL state coverage: $count snapshots for $expected cells"; exit 1; }
cells=out/cells
for f in "$tests"/*.snapshot.html; do
  cell=$(basename "$f" .snapshot.html)
  [ -f "$cells/$cell.html" ] || { echo "FAIL standalone page missing for $cell"; exit 1; }
  grep -q 'href="../styles.css"' "$cells/$cell.html" || { echo "FAIL standalone page lacks stylesheet link: $cell"; exit 1; }
done
[ -f out/styles.css ] || { echo "FAIL shared stylesheet missing"; exit 1; }
hash1=$(shasum "$tests"/*.snapshot.html | shasum)
python3 scripts/generate.py >/dev/null
"$binary" test --verify ./components >/dev/null
hash2=$(shasum "$tests"/*.snapshot.html | shasum)
[ "$hash1" = "$hash2" ] || { echo "FAIL snapshots are not deterministic"; exit 1; }
echo "PASS matrix renders 4 cells from real component source"
echo "PASS collapsed and expanded markup carry state-driven classes and aria"
echo "PASS empty props fixture renders no leaves"
echo "PASS snapshots verify cleanly and are byte deterministic"
echo "PASS every declared state x fixture has a snapshot cell"
echo "PASS every cell has a standalone page linking the relative stylesheet"
