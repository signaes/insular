+++
id = "insular-0092"
title = "Update mrk-css to 0.2.1 (mrk 0.11.1 dedupe)"
state = "done"
owner = "opencode"
attempts = 1
created = "2026-12-21T08:51:47Z"
+++

mrk-css 0.2.1 is published on crates.io and updates its mrk dependency from 0.10 to 0.11 (resolved to 0.11.1), removing the duplicate mrk 0.10.0 in Cargo.lock.

Tasks:
- Bump workspace `mrk-css = "0.2.1"` and update Cargo.lock.
- Confirm `cargo tree --duplicates` no longer reports multiple mrk versions (mrk-css resolves to mrk 0.11.1).
- Run cargo fmt/clippy/test/doc, cargo machete/audit, and full ./scripts/check.sh including coverage/e2e/smoke.
- Update PLAN.md decision log and research/unpublished-dependencies.md (mrk-css duplicate note).
- Commit/push per convention; tag only if requested.

## Done evidence

Bumped workspace mrk-css 0.2.0 -> 0.2.1; Cargo.lock now has single mrk 0.11.1 (no mrk 0.10.0, cargo tree --duplicates reports no mrk split). Updated PLAN decision 154, docs/checks.md, research/unpublished-dependencies.md. Full ./scripts/check.sh exit 0 (coverage 100%, npm checks, 108 e2e passed/30 skipped, smoke).
