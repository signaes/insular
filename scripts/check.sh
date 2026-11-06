#!/usr/bin/env bash
set -euo pipefail

repo_root=$(cd "$(dirname "$0")/.." && pwd)
cd "$repo_root"

cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
# Also exercise the server feature so dev/gallery stay compilable.
cargo clippy -p insular-cli --features server --all-targets -- -D warnings
cargo test --workspace
# Exercise server-only tests (gallery, dev handlers).
cargo test -p insular-cli --features server

cargo build -p insular-cli
cargo build -p insular-cli --features server

# Validate the TypeScript runtime: types, tests, and bundle-size budget.
cd "$repo_root/js/runtime"
npm run typecheck
npm test
npm run check-size

# Validate the salt interactivity layer.
cd "$repo_root/js/salt"
npm run typecheck
npm test
npm run check-size

# Validate gallery components in real browsers.
cd "$repo_root/js/e2e"
npm run typecheck
npm test
cd "$repo_root"

# Validate the CLI against a freshly scaffolded site so the workspace root
# (which is not a site) does not confuse the commands.
tmp_base=$(mktemp -d)
tmp_site="$tmp_base/site"
trap 'rm -rf "$tmp_base"' EXIT

cargo run --quiet --manifest-path "$repo_root/Cargo.toml" -p insular-cli --bin insular -- new "$tmp_site"
cargo run --quiet --manifest-path "$repo_root/Cargo.toml" -p insular-cli --bin insular -- check "$tmp_site"

out_dir=$(mktemp -d "$tmp_site/out.XXXXXX")
cargo run --quiet --manifest-path "$repo_root/Cargo.toml" -p insular-cli --bin insular -- build "$tmp_site" --out "$(basename "$out_dir")"
