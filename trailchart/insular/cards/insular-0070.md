+++
id = "insular-0070"
title = "Audit unpublished dependencies and publish order before publishing insular"
state = "done"
owner = "audit-deps"
attempts = 1
created = "2026-12-19T09:32:49Z"
+++

After the review-finding fixes land, audit every dependency that is unpublished/local/path-based and must be published before insular itself.

Scope:
- Inspect Cargo.toml (workspace members, workspace.dependencies, [patch.crates-io]), Cargo.lock, and all path dependencies including sibling crates (mrk, mrk-html, mrk-components, mrk-css, tokens-color, etc.).
- Check which crates are publish=false vs publishable; identify internal crates (insular-core, insular-macros, insular, insular-cli, insular-email, insular-lsp) and which need crates.io publication and in what order.
- Check current versions and crates.io availability/ownership where possible; note git/path deps, version pins, removed patches, and release order.
- Produce a dependency publish checklist with required version bumps/tagging/order and blockers. Read-only audit; do not publish anything.
