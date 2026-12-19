#!/usr/bin/env bash
set -euo pipefail

repo_root=$(cd "$(dirname "$0")/.." && pwd)
cd "$repo_root"

# Coverage gate (RUST-15 / GEN-19). The default report prints Regions,
# Functions, and Lines together; regions are reported alongside as a secondary
# signal while lines and functions are gated at 100%.
cargo llvm-cov --workspace --all-targets \
  --fail-under-lines 100 \
  --fail-under-functions 100 \
  "$@"
