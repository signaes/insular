+++
id = "insular-0079"
title = "tokens-color 0.1.5: verify crates.io resolution and update audit docs"
state = "done"
owner = "opencode"
attempts = 1
created = "2026-12-21T00:14:44Z"
+++

tokens-color 0.1.5 is now published on crates.io (it is a transitive dependency of mrk-css 0.2.0: tokens-color ^0.1.5).

Tasks:
- Confirm insular has no direct path/patch dependency on tokens-color; after mrk-css 0.2.0 migration, verify Cargo.lock resolves crates.io tokens-color 0.1.5 (not the old local path 0.1.0) via `cargo tree -i tokens-color` and `cargo tree --workspace -i tokens-color`.
- Update `research/unpublished-dependencies.md` to mark tokens-color published at 0.1.5, remove it from blockers/publish order, and note the resolved dependency chain.
- If any local path/patch reference remains, remove it or report why.
- Record commands/evidence.

## Done evidence

Verified tokens-color 0.1.5 resolves from crates.io via mrk-css 0.2.0 (cargo tree -i tokens-color); no local path/patch remains; updated research/unpublished-dependencies.md with published status and updated publish order. Full scripts/check.sh exit 0.
