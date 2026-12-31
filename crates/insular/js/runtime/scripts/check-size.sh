#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."

# Budgets for the runtime modules that ship to the browser.
RAW_BUDGET=71680      # 70 KiB (island runtime modules incl. effects, component VNodes, lifecycle/events/channels)
GZIP_BUDGET=21504     # 21 KiB

MODULES=(
  dist/runtime.js
  dist/vdom.js
  dist/expr.js
  dist/diffpatch.js
  dist/island.js
  dist/events.js
  dist/focus.js
  dist/drag.js
  dist/component.js
  dist/bridge.js
  dist/effects.js
  dist/channel.js
)

raw_total=0
for f in "${MODULES[@]}"; do
  if [[ ! -f "$f" ]]; then
    echo "error: missing runtime module $f" >&2
    exit 1
  fi
  size=$(wc -c < "$f")
  raw_total=$((raw_total + size))
done

gzip_total=0
for f in "${MODULES[@]}"; do
  size=$(gzip -c "$f" | wc -c)
  gzip_total=$((gzip_total + size))
done

echo "runtime bundle size: ${raw_total} bytes raw, ${gzip_total} bytes gzipped"

fail=0
if (( raw_total > RAW_BUDGET )); then
  echo "error: raw size ${raw_total} exceeds budget ${RAW_BUDGET}" >&2
  fail=1
fi
if (( gzip_total > GZIP_BUDGET )); then
  echo "error: gzipped size ${gzip_total} exceeds budget ${GZIP_BUDGET}" >&2
  fail=1
fi

if (( fail == 0 )); then
  echo "runtime bundle size OK (raw budget ${RAW_BUDGET}, gzip budget ${GZIP_BUDGET})"
fi

exit $fail
