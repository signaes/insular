#!/usr/bin/env bash
set -euo pipefail

repo_root=$(cd "$(dirname "$0")/.." && pwd)
cd "$repo_root"

target=$(command -v insular || true)
if [ -z "$target" ]; then
    echo "error: no existing insular binary found in PATH" >&2
    exit 1
fi

features="${INSULAR_FEATURES:-}"
if [ -n "$features" ]; then
    echo "building insular in release mode with features: $features"
    cargo build --release -p insular-cli --bin insular --features "$features"
else
    echo "building insular in release mode"
    cargo build --release -p insular-cli --bin insular
fi

built="$repo_root/target/release/insular"

if [ ! -f "$built" ]; then
    echo "error: built binary not found at $built" >&2
    exit 1
fi

"$built" --version >/dev/null || {
    echo "error: built binary does not run" >&2
    exit 1
}

backup="$target.backup.$(date +%Y%m%d%H%M%S)"
if cp "$target" "$backup" 2>/dev/null; then
    echo "backed up existing binary to $backup"
else
    echo "warning: could not back up existing binary (continuing anyway)" >&2
fi

if cp "$built" "$target"; then
    echo "installed $built -> $target"
else
    echo "permission denied, retrying with sudo..."
    sudo cp "$built" "$target"
    echo "installed $built -> $target"
fi
