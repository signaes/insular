#!/usr/bin/env bash
# Point Git at the tracked hooks in .githooks/.
set -euo pipefail

repo_root=$(cd "$(dirname "$0")/.." && pwd)
cd "$repo_root"

git config core.hooksPath .githooks
echo "git hooks installed from .githooks/ (pre-commit: unit tests; pre-push: full gate on release tags)"
