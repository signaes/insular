+++
id = "insular-0087"
title = "design-md 0.2.0: verify migration, update docs/PLAN and commit"
state = "done"
owner = "opencode"
attempts = 1
created = "2026-12-21T08:16:01Z"
+++

Follow-up to insular-0086 (design-md generic API migration).

- Review the design module wrapper/tests for full coverage and behavior parity (generic DESIGN.md fixtures, typography defaults, component references, CSS output, missing/I/O/parse/flatten errors).
- Run cargo fmt --all -- --check, clippy workspace + server, cargo test --workspace, cargo doc --workspace --no-deps, cargo machete/audit, and ./scripts/check.sh including the 100% coverage gate.
- Update PLAN.md §11 decision log (design-md 0.2.0 generic parsing replaces local serde_yaml design flattening) and research/unpublished-dependencies.md if needed.
- Commit/push using repository convention (and tag a new version if requested).

## Done evidence

Verified design-md migration with full scripts/check.sh (exit 0, coverage 100% lines/functions, e2e 108 passed/30 skipped); updated PLAN.md decision 151 and research/unpublished-dependencies.md; committed and pushed main.
