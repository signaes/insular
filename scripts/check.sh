#!/usr/bin/env bash
set -euo pipefail

repo_root=$(cd "$(dirname "$0")/.." && pwd)
cd "$repo_root"

cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# Validate the CLI against a freshly scaffolded site so the workspace root
# (which is not a site) does not confuse the commands.
tmp_base=$(mktemp -d)
tmp_site="$tmp_base/site"
trap 'rm -rf "$tmp_base"' EXIT

cargo run --quiet --manifest-path "$repo_root/Cargo.toml" --bin insular -- new "$tmp_site"
cargo run --quiet --manifest-path "$repo_root/Cargo.toml" --bin insular -- check "$tmp_site"

out_dir=$(mktemp -d "$tmp_site/out.XXXXXX")
cargo run --quiet --manifest-path "$repo_root/Cargo.toml" --bin insular -- build "$tmp_site" --out "$(basename "$out_dir")"
