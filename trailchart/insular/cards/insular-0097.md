+++
id = "insular-0097"
title = "Add GitHub Actions CI check"
state = "idle"
created = "2026-12-21T09:07:59Z"
+++

Add .github/workflows/ci.yml that runs the repository gate on push/PR against the GitHub origin: Rust 1.99.1 toolchain, Node setup, npm ci in crates/insular/js/runtime, crates/insular/js/salt, js/e2e, Playwright browsers, cargo-machete/cargo-audit/cargo-llvm-cov as needed, and ./scripts/check.sh. Verify YAML syntax and document CI in docs/checks.md and PLAN (RUST-09).
