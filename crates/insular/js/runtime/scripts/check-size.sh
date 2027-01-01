#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."

# Budgets for the runtime modules that ship to the browser.
RAW_BUDGET=40960      # 40 KiB (island runtime modules, minified at build time)
GZIP_BUDGET=16384     # 16 KiB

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

# The standalone motion bundle is generated tree-shaken per page; this
# measures the worst case when every motion feature module is included.
MOTION_RAW_BUDGET=16384  # 16 KiB
MOTION_GZIP_BUDGET=7168  # 7 KiB
MOTION_MODULES=(
  dist/motion/style.js
  dist/motion/state.js
  dist/motion/driver.js
  dist/motion/spring.js
  dist/motion/gesture.js
  dist/motion/presence.js
  dist/motion/path.js
  dist/motion/core.js
)

motion_raw=0
for f in "${MOTION_MODULES[@]}"; do
  if [[ ! -f "$f" ]]; then
    echo "error: missing motion module $f" >&2
    exit 1
  fi
  size=$(wc -c < "$f")
  motion_raw=$((motion_raw + size))
done

motion_gzip=0
for f in "${MOTION_MODULES[@]}"; do
  size=$(gzip -c "$f" | wc -c)
  motion_gzip=$((motion_gzip + size))
done

echo "motion bundle size: ${motion_raw} bytes raw, ${motion_gzip} bytes gzipped"

if (( motion_raw > MOTION_RAW_BUDGET )); then
  echo "error: motion raw size ${motion_raw} exceeds budget ${MOTION_RAW_BUDGET}" >&2
  fail=1
fi
if (( motion_gzip > MOTION_GZIP_BUDGET )); then
  echo "error: motion gzipped size ${motion_gzip} exceeds budget ${MOTION_GZIP_BUDGET}" >&2
  fail=1
fi

if (( fail == 0 )); then
  echo "motion bundle size OK (raw budget ${MOTION_RAW_BUDGET}, gzip budget ${MOTION_GZIP_BUDGET})"
fi

# Per-module and per-usage footprint report and budgets.
if ! node scripts/usage-report.mjs; then
  fail=1
fi

exit $fail
