+++
id = "insular-0084"
title = "Switch mrk-parse-html to crates.io 0.1.0 and record mrk-style 0.1.0"
state = "done"
owner = "opencode"
attempts = 1
created = "2026-12-21T01:21:14Z"
+++

mrk-parse-html 0.1.0 and mrk-style 0.1.0 are now published on crates.io.

Tasks:
- Update root Cargo.toml `mrk-parse-html` from path `../mrk-html` to crates.io `"0.1.0"`; keep member crates on `workspace = true`.
- Update Cargo.lock via cargo update/check; verify `cargo tree --workspace -i mrk-parse-html` resolves crates.io 0.1.0 (no local path).
- Verify full workspace: fmt, clippy, tests, doc, coverage/scripts/check.sh.
- Update docs/PLAN/research: mrk-parse-html published (remove from unpublished blockers/path list; update PLAN dependency example/decision row); record mrk-style 0.1.0 published in research/unpublished-dependencies.md and note insular does not currently depend on it (mrk-components remains unpublished path sibling).

## Done evidence

Switched workspace mrk-parse-html from path ../mrk-html to crates.io 0.1.0; Cargo.lock updated and cargo tree -i mrk-parse-html confirms registry resolution. Updated PLAN/docs/checks/research with mrk-parse-html and mrk-style 0.1.0 published status; mrk-components remains the only local patched sibling. Full scripts/check.sh exit 0.
