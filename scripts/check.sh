#!/usr/bin/env bash
set -euo pipefail

repo_root=$(cd "$(dirname "$0")/.." && pwd)
cd "$repo_root"

cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
# Also exercise the server feature so dev/gallery stay compilable.
cargo clippy -p insular-cli --features server --all-targets -- -D warnings
# Exercise the email feature surface (`insular email render` / `types`).
cargo clippy -p insular-cli --features email --all-targets -- -D warnings
cargo test --workspace
# Exercise server-only tests (gallery, dev handlers).
cargo test -p insular-cli --features server
# Exercise email CLI tests.
cargo test -p insular-cli --features email

cargo doc --workspace --no-deps
cargo machete
cargo audit

# Coverage gate: 100% lines and functions (RUST-15 / GEN-19).
./scripts/coverage.sh

cargo build -p insular-cli
cargo build -p insular-cli --features server

# Validate example stylesheets: design tokens, OKLCH colors, contrast, print.
cargo run --quiet --manifest-path "$repo_root/Cargo.toml" -p insular-cli --bin insular -- check --css

# Validate the TypeScript packages: types, lint, format, tests, and size budgets.
cd "$repo_root/crates/insular/js/runtime"
npm run check

cd "$repo_root/crates/insular/js/salt"
npm run check

# Validate gallery components, accessibility (axe-core), and HTML in real browsers.
cd "$repo_root/js/e2e"
npm run check
cd "$repo_root"

# Validate the checked-in example site with the workspace CLI.
cargo run --quiet --manifest-path "$repo_root/Cargo.toml" -p insular-cli --bin insular -- check examples/site

# Validate the CLI against a freshly scaffolded site so the workspace root
# (which is not a site) does not confuse the commands.
tmp_base=$(mktemp -d)
tmp_site="$tmp_base/site"
trap 'rm -rf "$tmp_base"' EXIT

cargo run --quiet --manifest-path "$repo_root/Cargo.toml" -p insular-cli --bin insular -- new "$tmp_site"
cargo run --quiet --manifest-path "$repo_root/Cargo.toml" -p insular-cli --bin insular -- check "$tmp_site"

out_dir=$(mktemp -d "$tmp_site/out.XXXXXX")
cargo run --quiet --manifest-path "$repo_root/Cargo.toml" -p insular-cli --bin insular -- build "$tmp_site" --out "$(basename "$out_dir")"
