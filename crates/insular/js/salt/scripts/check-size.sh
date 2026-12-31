#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."

# Budgets for the salt modules that may ship to the browser.
# The generated out/salt.js is tree-shaken, so this measures the worst-case
# bundle when every built-in action, modifier, and filter is used.
RAW_BUDGET=18432     # 18 KiB (minified at build time; worst case includes every feature)
GZIP_BUDGET=10240    # 10 KiB

MODULES=(
  dist/core.js
  dist/targets.js
  dist/bridge.js
  dist/bridge-links.js
  dist/bridge-stream.js
  dist/view-transitions.js
  dist/scopes.js
  dist/scopes/parent.js
  dist/scopes/closest.js
  dist/scopes/children.js
  dist/scopes/siblings.js
  dist/filters/keyboard.js
  dist/actions/toggle.js
  dist/actions/toggle-exclusive.js
  dist/actions/show.js
  dist/actions/hide.js
  dist/actions/add-class.js
  dist/actions/remove-class.js
  dist/actions/set-attr.js
  dist/actions/set-url.js
  dist/actions/send.js
  dist/actions/get.js
  dist/actions/post.js
  dist/actions/request.js
  dist/actions/get-component.js
  dist/actions/post-component.js
  dist/actions/put-component.js
  dist/modifiers/prevent-default.js
  dist/modifiers/stop-propagation.js
  dist/modifiers/stop-immediate-propagation.js
  dist/mod.js
)

raw_total=0
for f in "${MODULES[@]}"; do
  if [[ ! -f "$f" ]]; then
    echo "error: missing salt module $f" >&2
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

echo "salt bundle size: ${raw_total} bytes raw, ${gzip_total} bytes gzipped"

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
  echo "salt bundle size OK (raw budget ${RAW_BUDGET}, gzip budget ${GZIP_BUDGET})"
fi

exit $fail
