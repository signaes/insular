#!/usr/bin/env bash
# Point Git at the tracked hooks in .githooks/.
set -euo pipefail

repo_root=$(cd "$(dirname "$0")/.." && pwd)
cd "$repo_root"

git config core.hooksPath .githooks
echo "git hooks installed from .githooks/ (pre-commit: snagsniffer check + unit tests; pre-push: snagsniffer history/check + full gate on release tags)"
