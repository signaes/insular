+++
id = "insular-0110"
title = "Publish insular-cli, insular-email, and insular-lsp 0.6.0-alpha.1"
state = "in_progress"
owner = "opencode"
claimed_at = "2026-12-21T11:37:07Z"
attempts = 1
created = "2026-12-21T11:37:07Z"
+++

Publish the remaining internal crates to reserve crates.io names and make CLI/email/LSP installable.

Steps:
- Remove `publish = false` from insular-cli, insular-email, insular-lsp; add per-crate README.md and LICENSE-MIT, readme/documentation metadata, keywords/categories.
- Check package contents and `cargo publish --dry-run --locked` for insular-email, insular-lsp, and insular-cli (all dependencies already published).
- Publish in order: insular-email, insular-lsp, insular-cli (0.6.0-alpha.1).
- Verify crates.io API shows all three versions; update docs/README/PLAN/dependency audit and trailchart cards; run full gate if code/manifests change; commit/push.
