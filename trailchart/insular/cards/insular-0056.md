+++
id = "insular-0056"
title = "H1 Document and pin component-hash unification"
state = "done"
owner = "fix-cli"
attempts = 1
created = "2026-12-19T09:32:29Z"
+++

Review finding H1. crates/insular-cli/src/add/verify.rs:36-51 unified add/package component hashing to a single sha256 hex (previously add double-hashed and package single-hashed). It is a genuine interop fix, but it changed behavior inside card insular-0038 which says "purely structural", PLAN §11 has no decision row, and lock hashes written by CLI <=0.4.3 won't re-verify under manifest version 1.

Tasks:
- Append a PLAN.md §11 decision row documenting the unification, date, reason, and compatibility impact for old lock hashes (GEN-05).
- Correct the card/record claim so insular-0038 is not described as purely structural (add a note to the card or PLAN; do not silently rewrite history).
- Add a hardcoded vector test pinning compute_component_hash output (algorithm contract), plus verify behavior in tests.
- Do not weaken tests; keep cargo fmt/clippy/test green.
