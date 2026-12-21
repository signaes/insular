+++
id = "insular-0075"
title = "mrk-css 0.2.0 + mrk 0.11.1 + tokens-color 0.1.5: run full verification gate"
state = "done"
owner = "opencode"
attempts = 1
created = "2026-12-21T00:12:27Z"
+++

Run the project's real verification after the combined mrk-css 0.2.0, mrk 0.11.1, and tokens-color 0.1.5 migrations:
- cargo fmt --all -- --check
- cargo clippy --workspace --all-targets -- -D warnings (plus server feature clippy)
- cargo test --workspace (and feature-gated server tests)
- cargo doc --workspace --no-deps
- cargo machete / cargo audit if part of scripts/check.sh
- ./scripts/check.sh (includes coverage 100% line/function gate, CSS/JS/e2e, smoke tests)
- `insular test examples/gallery` if relevant
Fix every failure/warning without weakening tests; record exact commands/results and any remaining failures/API concerns.

## Done evidence

Full verification passed: cargo fmt --all --check, cargo clippy --workspace --all-targets -- -D warnings, server clippy, cargo test --workspace, cargo doc --workspace --no-deps (0 warnings), cargo machete/audit via scripts/check.sh, coverage gate 100% lines/functions, CSS/JS/e2e checks, and smoke tests. scripts/check.sh exit 0.
